use laravel::axum::http::{HeaderValue, header};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::mcp::Mcp;

/// Hides the MCP server when it is off, and keeps its answers out of every cache.
#[middleware]
pub async fn mcp_server(request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_unless(laravel::config().section::<Mcp>().enabled, 404)?;

    let mut response = next.run(request).await.into_http();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));

    Ok(Response::from_http(response))
}
