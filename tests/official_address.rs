#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/site.rs"]
mod site;

use chamber::Registry;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use site::{ANA, expense, publish};

const OFFICIAL: &str = "https://site.example";
const ANA_PAGE: &str = "/deputados/900001-deputada-inventada";

fn with(settings: &[(&'static str, &'static str)]) -> Application {
    app::testing::configure()
        .with_env("APP_URL", OFFICIAL)
        .with_envs(settings.iter().copied())
        .create()
}

fn official() -> Application {
    with(&[])
}

fn asking() -> Application {
    with(&[("ASK_MODE", "on"), ("MCP_ENABLED", "false")])
}

#[laravel::test(app = official)]
async fn the_map_has_the_pages_worth_listing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    app.get("/sitemap.xml").await.assert_ok();
    publish(&app, &Registry::default(), &[expense(ANA, "2023-05", "1.00", &[])]).await;

    let response = app.get("/sitemap.xml").header("Host", "evil.example").await;
    response
        .assert_ok()
        .assert_header("Content-Type", "application/xml; charset=utf-8");
    let text = response.text();
    let found: Vec<&str> = text
        .split("<loc>")
        .skip(1)
        .map(|rest| rest.split_once("</loc>").unwrap().0)
        .collect();
    for page in ["/", "/ranking", "/metodologia", "/conectar-ia", ANA_PAGE] {
        assert!(found.contains(&format!("{OFFICIAL}{page}").as_str()), "{page}");
    }
    assert!(found.iter().all(|address| address.starts_with(OFFICIAL)));
    for absent in ["fornecedores", "comparar", "despesas", "perguntar", "?", "evil"] {
        assert!(!found.iter().any(|address| address.contains(absent)), "{absent}");
    }
    // None of them says that it shouldn't be listed.
    for address in found.iter().take(8) {
        app.get(address.strip_prefix(OFFICIAL).unwrap())
            .await
            .assert_ok()
            .assert_header_missing("X-Robots-Tag");
    }

    Ok(())
}

#[laravel::test(app = asking)]
async fn the_map_follows_the_settings(app: Application) {
    let map = app.get("/sitemap.xml").await;

    assert!(map.text().contains("<loc>https://site.example/perguntar</loc>"));
    assert!(!map.text().contains("conectar-ia"));
}

#[laravel::test(app = official)]
async fn the_robots_are_told_where_the_map_is(app: Application) {
    let response = app.get("/robots.txt").header("Host", "evil.example").await;

    response.assert_ok();
    assert_eq!(
        response.text(),
        "User-agent: *\nDisallow:\n\nSitemap: https://site.example/sitemap.xml\n"
    );
}

#[laravel::test(app = official)]
async fn without_an_address_there_is_no_security_contact(app: Application) {
    app.get("/.well-known/security.txt").await.assert_not_found();
}

fn with_contact() -> Application {
    with(&[("CONTACT_EMAIL", "contato@example.com")])
}

#[laravel::test(app = with_contact)]
async fn the_security_contact_never_expires(app: Application) {
    for (now, expires) in [
        ("2026-12-28T12:00:00Z", "2027-06-28"),
        ("2027-08-31T12:00:00Z", "2028-02-29"),
    ] {
        app.travel_to(now.parse::<Timestamp>().unwrap());
        let response = app.get("/.well-known/security.txt").await;

        response.assert_ok();
        assert_eq!(
            response.text(),
            format!(
                "Contact: mailto:contato@example.com\nExpires: {expires}T00:00:00Z\nPreferred-Languages: pt\n\
                 Canonical: https://site.example/.well-known/security.txt\n"
            )
        );
    }
}

fn redirecting() -> Application {
    with(&[("REDIRECT_TO_APP_URL", "true"), ("MCP_OTHER_HOSTS", "hosting.example")])
}

#[laravel::test(app = redirecting)]
async fn other_addresses_lead_to_the_official_one(app: Application) {
    for path in [
        "/",
        "/ranking?periodo=2024&uf=SP",
        "/robots.txt",
        "/unknown",
        "/@evil.example",
    ] {
        for host in ["hosting.example", "evil.example:8000"] {
            app.get(path)
                .header("Host", host)
                .await
                .assert_status(301)
                .assert_header("Location", &format!("{OFFICIAL}{path}"))
                .assert_header("Cache-Control", "no-store");
        }
    }
    app.get("//evil.example")
        .header("Host", "hosting.example")
        .await
        .assert_status(400);

    // A page that was already open leaves with a full visit.
    app.get("/ranking")
        .header("Host", "hosting.example")
        .header("X-Inertia", "true")
        .await
        .assert_status(409)
        .assert_header("X-Inertia-Location", &format!("{OFFICIAL}/ranking"));

    for host in ["site.example", "SITE.example", "site.example:443"] {
        app.get("/metodologia").header("Host", host).await.assert_ok();
    }
    app.get("/up").header("Host", "10.0.0.1").await.assert_ok();
    app.post("/").header("Host", "hosting.example").await.assert_status(405);
    app.get("/mcp")
        .header("Host", "hosting.example")
        .await
        .assert_status(405);
}

/// Any other host, including the ones that only look like an accepted one.
const REFUSED: [&str; 7] = [
    "evil.example",
    "a.hosting.example",
    "nothosting.example",
    "hosting.example.evil.example",
    "a.site.example",
    "notsite.example",
    "example",
];

async fn assert_connectors(app: &Application, host: &str, status: u16) {
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    assert_eq!(
        mcp::request(app, list).header("Host", host).await.status(),
        status,
        "{host}"
    );
}

#[laravel::test(app = redirecting)]
async fn the_connectors_work_at_the_listed_addresses_and_at_no_other(app: Application) {
    for host in [
        "site.example",
        "hosting.example",
        "HOSTING.example",
        "hosting.example:443",
    ] {
        assert_connectors(&app, host, 200).await;
    }
    for host in REFUSED {
        assert_connectors(&app, host, 403).await;
    }
    // The list is only of hosts: a page of the other address is still another site.
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    mcp::request(&app, list)
        .header("Host", "hosting.example")
        .header("Origin", "https://hosting.example")
        .await
        .assert_status(403);
}

#[laravel::test(app = official)]
async fn without_a_list_the_connectors_only_work_at_the_official_address(app: Application) {
    assert_connectors(&app, "site.example", 200).await;
    for host in REFUSED.into_iter().chain(["hosting.example"]) {
        assert_connectors(&app, host, 403).await;
    }
}

#[laravel::test(app = official)]
async fn nobody_is_sent_anywhere_until_it_is_turned_on(app: Application) {
    app.get("/metodologia")
        .header("Host", "hosting.example")
        .await
        .assert_ok();
}
