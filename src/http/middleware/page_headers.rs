use laravel::axum::http::{HeaderValue, header};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// What a page may load. The HTML is cached, so the script that chooses the theme is allowed by its
/// hash: a nonce would be the same for everyone. Only the `style` attribute is open, because it has
/// the size of the bars.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; \
    script-src 'self' 'sha256-bnIYDQ2y7czKue5LRnNDevcZt4WHPHpX9TYTrbJwnmw='; \
    style-src 'self'; \
    style-src-attr 'unsafe-inline'; \
    img-src 'self' data: https://www.camara.leg.br/internet/deputado/bandep/; \
    connect-src 'self'; \
    object-src 'none'; \
    base-uri 'none'; \
    form-action 'self'; \
    frame-ancestors 'none'";

/// Adds the headers that limit what a page can do. Runs around everything else, so that pages from
/// the cache have them too.
#[middleware]
pub async fn secure_pages(request: Request, next: Next) -> laravel::Result<Response> {
    Ok(with_page_limits(next.run(request).await))
}

/// The response with the headers, when it is a page. Errors that no route answers, such as a refused
/// method, only become a page after the middleware, so the error handler calls this too.
pub fn with_page_limits(response: Response) -> Response {
    let mut response = response.into_http();
    let headers = response.headers_mut();
    let is_page = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"text/html"));

    if is_page {
        for (name, value) in [
            ("cross-origin-opener-policy", "same-origin"),
            ("permissions-policy", "camera=(), geolocation=(), microphone=()"),
            ("x-frame-options", "DENY"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        if !uses_vite_server() {
            headers.insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(CONTENT_SECURITY_POLICY),
            );
        }
    }

    Response::from_http(response)
}

/// In development, Vite adds its own inline scripts and styles, which change all the time.
fn uses_vite_server() -> bool {
    let config = laravel::config();

    config.app.env.is_local() && config.app.public_path("hot").exists()
}
