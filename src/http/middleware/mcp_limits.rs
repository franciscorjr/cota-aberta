use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::config::mcp::Mcp;
use crate::support::secret_code;

const PER_MINUTE: u32 = 60;
const PER_DAY: u32 = 1000;
/// Of everyone in the shared networks together.
const SHARED_PER_MINUTE: u32 = 600;
const SHARED_PER_DAY: u32 = 20_000;

/// Limits what each visitor asks the MCP server. The framework would keep the address of the visitor
/// in the cache, so the count goes by a code that nobody can turn back into one.
#[middleware]
pub async fn limit_visitors(request: Request, next: Next) -> laravel::Result<Response> {
    let today = laravel::time::today();
    if laravel::config().section::<Mcp>().shared_networks.contain(request.ip()) {
        return Throttle::per_minute(SHARED_PER_MINUTE)
            .and(Limit::per_day(SHARED_PER_DAY))
            .bucket("mcp-shared")
            .by(today.to_string())
            .handle(request, next)
            .await;
    }
    // Changes every day, so that nobody is followed from one to the next...
    let visitor = format!("mcp|{today}|{}", request.ip_network());

    Throttle::per_minute(PER_MINUTE)
        .and(Limit::per_day(PER_DAY))
        .bucket("mcp")
        .by(secret_code(&visitor)?)
        .handle(request, next)
        .await
}
