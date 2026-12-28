#[path = "support/mcp.rs"]
mod mcp;

use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use mcp::request;

const PROXY: [u8; 4] = [10, 0, 0, 1];
const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

/// As in production, where the request comes from the proxy of the hosting.
fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_env("CACHE_STORE", "database")
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
        })
        .create()
}

/// Stops the clock, so that nothing is given back while the test asks.
fn start_day(app: &Application) {
    app.travel_to("2026-12-26T09:00:00Z".parse::<Timestamp>().unwrap());
}

async fn from(app: &Application, forwarded: &str) -> TestResponse {
    request(app, LIST)
        .with_ip(PROXY)
        .header("X-Forwarded-For", forwarded)
        .await
}

#[laravel::test(app = behind_a_proxy)]
async fn a_visitor_who_asks_too_much_waits_and_the_others_do_not(app: Application) -> laravel::Result<()> {
    start_day(&app);
    for _ in 0..60 {
        from(&app, "192.0.2.1").await.assert_ok();
    }
    let refused = from(&app, "192.0.2.1").await;
    refused.assert_status(429).assert_header("Cache-Control", "no-store");
    let wait: u32 = refused.header("Retry-After").unwrap().parse()?;
    assert!((1..=60).contains(&wait), "{wait}");

    // What comes before the address that the proxy saw was written by the visitor.
    for forged in ["198.51.100.7, 192.0.2.1", "10.0.0.1, 192.0.2.1", "x, 192.0.2.1"] {
        from(&app, forged).await.assert_status(429);
    }
    for (header, value) in [
        ("CF-Connecting-IP", "198.51.100.7"),
        ("X-Real-IP", "198.51.100.7"),
        ("Forwarded", "for=198.51.100.7"),
    ] {
        request(&app, LIST)
            .with_ip(PROXY)
            .header("X-Forwarded-For", "192.0.2.1")
            .header(header, value)
            .await
            .assert_status(429);
    }
    from(&app, "192.0.2.2").await.assert_ok();
    // The pages have no limit.
    app.get("/metodologia").await.assert_ok();

    // Nothing that is stored has the address.
    let keys: Vec<String> = db::default_connection()?
        .query("SELECT concat(key, '|', value) FROM cache")
        .select_as()
        .await?;
    assert!(!keys.is_empty());
    assert!(!keys.iter().any(|key| key.contains("192.0.2")), "{keys:?}");

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn a_network_of_ipv6_is_a_single_visitor(app: Application) {
    start_day(&app);
    for number in 0..60 {
        from(&app, &format!("2001:db8:1:2:{number:x}::1")).await.assert_ok();
    }
    from(&app, "2001:db8:1:2:ffff::9").await.assert_status(429);
    from(&app, "2001:db8:1:3::1").await.assert_ok();
}

#[laravel::test(app = behind_a_proxy)]
async fn a_refused_message_also_counts(app: Application) {
    start_day(&app);
    for _ in 0..60 {
        request(&app, "{")
            .with_ip(PROXY)
            .header("X-Forwarded-For", "192.0.2.9")
            .await;
    }
    from(&app, "192.0.2.9").await.assert_status(429);
}

#[laravel::test(app = behind_a_proxy)]
async fn a_visitor_has_a_thousand_questions_a_day(app: Application) {
    start_day(&app);
    for _ in 0..16 {
        for _ in 0..60 {
            from(&app, "192.0.2.1").await.assert_ok();
        }
        app.travel(1.minute());
    }
    // The day gives a few back while it passes: 1,000 in 24 hours are 11 in 16 minutes.
    let mut answered = 960;
    while from(&app, "192.0.2.1").await.status() == 200 {
        answered += 1;
    }
    assert!((1000..=1012).contains(&answered), "{answered}");
    app.travel(2.minutes());
    from(&app, "192.0.2.1").await.assert_ok();
    app.travel(1.day());
    from(&app, "192.0.2.1").await.assert_ok();
}

#[laravel::test(app = behind_a_proxy)]
async fn the_connectors_of_claude_have_a_count_of_their_own(app: Application) {
    start_day(&app);
    // Every address of both networks is in the same count.
    let addresses = ["160.79.104.1", "160.79.111.254", "153.61.216.9", "153.61.223.1"];
    for address in addresses.iter().cycle().take(600) {
        from(&app, address).await.assert_ok();
    }
    for address in addresses {
        let refused = from(&app, address).await;
        refused.assert_status(429);
        assert!(refused.header("Retry-After").is_some());
    }
    from(&app, "192.0.2.1").await.assert_ok();
    from(&app, "160.79.112.1").await.assert_ok();

    // Writing one of their addresses in the header changes nothing.
    for _ in 0..59 {
        from(&app, "160.79.104.1, 192.0.2.1").await.assert_ok();
    }
    from(&app, "160.79.104.1, 192.0.2.1").await.assert_status(429);
}
