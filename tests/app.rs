use laravel::testing::prelude::*;

#[laravel::test]
async fn the_health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn unknown_pages_are_not_found(app: Application) {
    app.get("/unknown").await.assert_not_found();
}

#[laravel::test]
async fn responses_never_set_cookies(app: Application) {
    for path in ["/", "/unknown", "/up"] {
        app.get(path).await.assert_header_missing("Set-Cookie");
    }
}

#[laravel::test]
async fn writes_are_never_accepted(app: Application) {
    app.post("/").await.assert_client_error();
    app.put("/").await.assert_client_error();
    app.patch("/").await.assert_client_error();
    app.delete("/").await.assert_client_error();
}
