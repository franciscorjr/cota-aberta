use laravel::axum::http::{HeaderValue, Method, header};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::ask::Mode;

/// Hides the questions when they are off, and keeps them out of every cache. The search engines only
/// list them when the pages link to them. A question only comes from a page of the site: there is no cookie or token to tell it otherwise.
#[middleware]
pub async fn questions(request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_unless(Mode::current().answers(), 404)?;
    laravel::abort_unless(request.method() != Method::POST || is_from_the_site(&request), 403)?;

    let mut response = next.run(request).await.into_http();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if !Mode::current().is_public() {
        response
            .headers_mut()
            .insert("x-robots-tag", HeaderValue::from_static("noindex"));
    }

    Ok(Response::from_http(response))
}

/// Every browser sends `Origin` with a `POST`, and the recent ones also say where it came from.
fn is_from_the_site(request: &Request) -> bool {
    let address = |origin: &str| origin.split_once("://").map(|(_, address)| address.to_owned());
    let is_same_origin = request
        .header("Origin")
        .and_then(address)
        .is_some_and(|origin| Some(origin) == address(&request.origin()));

    is_same_origin
        && request
            .header("Sec-Fetch-Site")
            .is_none_or(|site| site == "same-origin")
}
