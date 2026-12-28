use cota_core::timeline::Timeline;
use laravel::axum::body::{Body, to_bytes};
use laravel::axum::http::{HeaderValue, Method, StatusCode, header};
use laravel::cache::{self, LockTimeout};
use laravel::container::Inject;
use laravel::context;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::deputies::ProfileQuery;
use crate::http::handlers::home::SearchQuery;
use crate::services::build::Build;
use crate::services::site::filters::{RankingFilters, RankingQuery, read_name, read_period, url_with};
use crate::services::site::version::{self, Version};

pub const CANONICAL_URL: &str = "canonical_url";
pub const SSR_MARKER: &str = r#"data-ssr="true""#;

/// Serves server-rendered pages from the cache. Must be the first middleware of the `web` group,
/// because Inertia renders the page after the route's own middleware.
#[middleware]
pub async fn page_cache(build: Inject<Build>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(version) = version::current().await? else {
        return Ok(next.run(request).await);
    };
    let Some(url) = cacheable_url(&request, &version.timeline()).await? else {
        return Ok(next.run(request).await);
    };

    let key = cache_key(&build, &version, &url);
    context::add_hidden(CANONICAL_URL, &url);

    match cache::get::<String>(&key).await {
        Ok(Some(html)) => return Ok(cached(html)),
        Ok(None) => {}
        Err(error) => {
            laravel::report(error);
            return with_page_headers(next.run(request).await, "BYPASS");
        }
    }

    let mut pending = Some((request, next));
    let mut response = None;

    // Both live outside the closure, so a failing lock loses neither the request nor the page...
    if let Err(error) = cache_page(&key, &url, &mut pending, &mut response).await
        && !error.is::<LockTimeout>()
    {
        laravel::report(error);
    }

    match (response, pending) {
        (Some(response), _) => response,
        (None, Some((request, next))) => with_page_headers(next.run(request).await, "BYPASS"),
        (None, None) => Err(laravel::abort(500)),
    }
}

/// Generates the page under a lock, so that simultaneous visits generate it only once.
async fn cache_page(
    key: &str,
    url: &str,
    pending: &mut Option<(Request, Next)>,
    response: &mut Option<laravel::Result<Response>>,
) -> laravel::Result<()> {
    // Longer than the 5 seconds that Inertia waits for the SSR server...
    cache::lock(&format!("lock:{key}"), 15.seconds())?
        .block(5.seconds())
        .get(async || {
            if let Some(html) = cache::get::<String>(key).await? {
                *response = Some(Ok(cached(html)));
            } else if let Some((request, next)) = pending.take() {
                *response = Some(generate(key, url, request, next).await);
            }

            Ok(())
        })
        .await
}

/// A new version changes the key, and so does each run that checks it, which changes the date the
/// pages show.
pub fn cache_key(build: &Build, version: &Version, url: &str) -> String {
    format!("html:{}:v{}:c{}:{url}", build.id, version.snapshot_id, version.run_id)
}

/// The normalized URL of a page that may be cached, or `None` for every other request.
async fn cacheable_url(request: &Request, timeline: &Timeline) -> laravel::Result<Option<String>> {
    if request.method() != Method::GET || request.headers().contains_key("X-Inertia") {
        return Ok(None);
    }

    Ok(match request.path() {
        // A search would be one page for each text...
        "/" => {
            let text = request.query::<SearchQuery>().await?.busca;

            text.as_deref().and_then(read_name).is_none().then(|| "/".to_owned())
        }
        path @ ("/metodologia" | "/conectar-ia") => Some(path.to_owned()),
        "/ranking" => {
            let filters = RankingFilters::read(request.query::<RankingQuery>().await?, timeline);

            // Every combination of filters, name or range would be more pages than the cache should hold...
            (filters.count() <= 1 && filters.name.is_none() && !filters.span.is_range()).then(|| filters.url(timeline))
        }
        path => match path
            .strip_prefix("/deputados/")
            .filter(|address| may_be_a_deputy(address))
        {
            Some(address) => {
                let period = request.query::<ProfileQuery>().await?.periodo;
                let period = read_period(period.as_deref(), timeline).map(|period| period.to_string());

                Some(url_with(&format!("/deputados/{address}"), [("periodo", period)]))
            }
            None => None,
        },
    })
}

/// Whether this has the form of a deputy's address, such as `123-ana-inventada`.
fn may_be_a_deputy(address: &str) -> bool {
    address.len() <= 100
        && address.starts_with(|first: char| first.is_ascii_digit())
        && address
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase() || byte == b'-')
}

/// Stores the page only when its handler agrees with the URL. It is the one that knows if a party or
/// a page exists, so nobody can fill the cache with addresses that show the same content.
async fn generate(key: &str, url: &str, request: Request, next: Next) -> laravel::Result<Response> {
    let (parts, body) = next.run(request).await.into_http().into_parts();
    let body = to_bytes(body, usize::MAX).await?;
    let mut outcome = "MISS";

    let is_html = parts
        .headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"text/html"));

    if parts.status == StatusCode::OK
        && is_html
        && !parts.headers.contains_key(header::SET_COOKIE)
        && let Ok(html) = std::str::from_utf8(&body)
        && was_server_rendered(html)
        && context::get_hidden::<String>(CANONICAL_URL).as_deref() == Some(url)
        && let Err(error) = cache::put(key, html, 1.day()).await
    {
        laravel::report(error);
        outcome = "BYPASS";
    }

    let response = laravel::axum::http::Response::from_parts(parts, Body::from(body));
    with_page_headers(Response::from_http(response), outcome)
}

/// Looks only at the root element, so page content can never pass for the marker.
fn was_server_rendered(html: &str) -> bool {
    html.split_once("<head>")
        .is_some_and(|(root, _)| root.contains(SSR_MARKER))
}

fn cached(html: String) -> Response {
    let mut response = laravel::axum::http::Response::new(Body::from(html));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );

    set_page_headers(response.headers_mut(), "HIT");
    Response::from_http(response)
}

fn with_page_headers(response: Response, outcome: &'static str) -> laravel::Result<Response> {
    let mut response = response.into_http();
    set_page_headers(response.headers_mut(), outcome);

    Ok(Response::from_http(response))
}

fn set_page_headers(headers: &mut laravel::axum::http::HeaderMap, outcome: &'static str) {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    headers.insert(header::VARY, HeaderValue::from_static("X-Inertia"));
    headers.insert("X-Page-Cache", HeaderValue::from_static(outcome));
}
