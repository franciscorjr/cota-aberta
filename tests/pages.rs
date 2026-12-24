mod support;

use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("verifiedOn", json!(null));

    support::publish_empty().await;
    app.get("/").await.assert_inertia().equals("verifiedOn", "2026-12-24");
}

#[laravel::test]
async fn the_theme_is_chosen_before_the_first_paint(app: Application) {
    let page = app.get("/").await;
    let html = page.text();
    let script = html.find("localStorage.getItem(\"cota-tema\")").unwrap();

    // The server never knows the theme, and no style or script may come before it is chosen.
    assert!(!html.contains("data-theme"));
    assert_eq!(html[..script].matches("<script").count(), 1);
    assert!(!html[..script].contains("stylesheet"));
}

#[laravel::test]
async fn the_ranking_lists_the_highest_use_first(app: Application) {
    app.get("/ranking?periodo=2025&sentido=maior")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Ranking")
        .has_count("deputies", 12)
        .equals("deputies.0.name", "Exemplo Alfa")
        .equals("deputies.11.name", "Exemplo Mi");
}

#[laravel::test]
async fn the_ranking_lists_the_lowest_use_first(app: Application) {
    app.get("/ranking?periodo=2026&sentido=menor")
        .await
        .assert_inertia()
        .equals("periodo", "2026")
        .equals("sentido", "menor")
        .equals("deputies.0.name", "Exemplo Lambda")
        .equals("deputies.11.name", "Exemplo Beta");
}

#[laravel::test]
async fn invalid_filters_use_the_defaults(app: Application) {
    for path in ["/ranking", "/ranking?periodo=1999&sentido=lado"] {
        app.get(path)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("periodo", "2025")
            .equals("sentido", "maior");
    }
}
