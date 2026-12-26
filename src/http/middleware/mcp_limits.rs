use hmac::{Hmac, KeyInit, Mac};
use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use sha2::Sha256;

use crate::support::hex;

const PER_MINUTE: u32 = 60;
const PER_DAY: u32 = 1000;

/// Limits what each visitor asks the MCP server. The framework would keep the address of the visitor
/// in the cache, so the count goes by a code that nobody can turn back into one.
#[middleware]
pub async fn limit_visitors(request: Request, next: Next) -> laravel::Result<Response> {
    let config = laravel::config();
    let key = config
        .app
        .key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("APP_KEY is not set"))?;
    let today = laravel::time::today().to_string();

    Throttle::per_minute(PER_MINUTE)
        .and(Limit::per_day(PER_DAY))
        .bucket("mcp")
        .by(visitor(key, &today, &request.ip_network()))
        .handle(request, next)
        .await
}

/// The code of a visitor, which changes every day so that nobody is followed from one to the next.
fn visitor(key: &str, day: &str, network: &str) -> String {
    let mut code = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("a key of any size is valid");
    code.update(format!("mcp|{day}|{network}").as_bytes());

    hex(&code.finalize().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_has_one_code_a_day_that_depends_on_the_key() {
        let code = visitor("chave", "2026-12-26", "192.0.2.1");

        assert_eq!(code, visitor("chave", "2026-12-26", "192.0.2.1"));
        for other in [
            visitor("chave", "2026-12-27", "192.0.2.1"),
            visitor("chave", "2026-12-26", "192.0.2.2"),
            visitor("outra", "2026-12-26", "192.0.2.1"),
        ] {
            assert_ne!(code, other);
        }
    }
}
