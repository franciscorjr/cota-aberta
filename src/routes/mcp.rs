use std::time::Duration;

use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::mcp;
use crate::http::middleware::{limit_visitors, mcp_server};

/// Above the limit of each question, so that a slow one still gets an answer that explains it.
const LONGEST_REQUEST: Duration = Duration::from_secs(12);

pub fn routes(route: &mut Router) {
    route.middleware(mcp_server).group(|route| {
        route
            .post("/mcp", mcp::store)
            .middleware(limit_visitors)
            .middleware(LimitBody::bytes(mcp::MAX_BODY_BYTES))
            .middleware(Timeout::after(LONGEST_REQUEST));
        // Without sessions there is nothing to listen to or to end...
        route.get("/mcp", mcp::refuse);
        route.delete("/mcp", mcp::refuse);
    });
}
