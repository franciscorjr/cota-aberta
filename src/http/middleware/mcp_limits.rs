use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::support::secret_code;

const PER_MINUTE: u32 = 60;
const PER_DAY: u32 = 1000;

/// Limits what each visitor asks the MCP server. The framework would keep the address of the visitor
/// in the cache, so the count goes by a code that nobody can turn back into one.
#[middleware]
pub async fn limit_visitors(request: Request, next: Next) -> laravel::Result<Response> {
    // Changes every day, so that nobody is followed from one to the next...
    let visitor = format!("mcp|{}|{}", laravel::time::today(), request.ip_network());

    Throttle::per_minute(PER_MINUTE)
        .and(Limit::per_day(PER_DAY))
        .bucket("mcp")
        .by(secret_code(&visitor)?)
        .handle(request, next)
        .await
}
