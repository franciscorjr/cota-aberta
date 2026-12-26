use laravel::prelude::*;

use crate::services::mcp;

pub use crate::services::mcp::MAX_BODY_BYTES;

pub async fn store(request: Request) -> laravel::Result<Response> {
    Ok(mcp::answer(request).await)
}

/// A server without sessions only takes `POST`.
pub async fn refuse() -> Response {
    ().into_response().with_status(405).with_header("Allow", "POST")
}
