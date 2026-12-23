use laravel::testing::prelude::*;

#[laravel::test]
async fn the_health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn unknown_pages_are_not_found(app: Application) {
    app.get("/unknown").await.assert_not_found();
}
