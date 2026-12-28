mod support;

use laravel::testing::prelude::*;

const PAGE: &str = "/conectar-ia";

fn at_another_address() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://site.example/")
        .create()
}

#[laravel::test(app = at_another_address)]
async fn the_address_is_the_official_one(app: Application) {
    support::publish_empty().await;

    app.get(PAGE)
        .header("Host", "evil.example")
        .await
        .assert_ok()
        .assert_header_missing("X-Robots-Tag")
        .assert_inertia()
        .component("Connection")
        .equals("address", "https://site.example/mcp")
        .equals("connects", true);
    app.get("/")
        .header("Host", "evil.example")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("mcpAddress", "https://site.example/mcp");
}

#[laravel::test]
async fn it_works_before_the_first_version(app: Application) {
    app.get(PAGE).await.assert_ok();
}

fn without_the_server() -> Application {
    app::testing::configure().with_env("MCP_ENABLED", "false").create()
}

#[laravel::test(app = without_the_server)]
async fn without_the_server_there_is_nothing_to_connect(app: Application) {
    support::publish_empty().await;

    app.get(PAGE).await.assert_not_found();
    app.get("/").await.assert_inertia().equals("mcpAddress", json!(null));
    app.get("/metodologia").await.assert_inertia().equals("connects", false);
}
