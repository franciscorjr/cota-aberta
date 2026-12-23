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
    for path in ["/", "/ranking", "/unknown", "/up"] {
        app.get(path).await.assert_header_missing("Set-Cookie");
    }
}

#[laravel::test]
async fn writes_are_never_accepted(app: Application) {
    for path in ["/", "/ranking"] {
        app.post(path).await.assert_status(405);
        app.put(path).await.assert_status(405);
        app.patch(path).await.assert_status(405);
        app.delete(path).await.assert_status(405);
    }
}
