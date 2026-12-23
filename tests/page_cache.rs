mod support;

use std::fs;
use std::path::PathBuf;

use app::http::middleware::cache_key;
use app::services::build::Build;
use laravel::cache;
use laravel::testing::prelude::*;

use support::FakeSsr;

const RANKING: &str = "/ranking?periodo=2025&sentido=maior";

#[tokio::test]
async fn the_second_visit_is_served_from_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();

    let first = app.get(RANKING).await;
    first
        .assert_ok()
        .assert_header("X-Page-Cache", "MISS")
        .assert_header("Cache-Control", "private, no-cache")
        .assert_header("Vary", "X-Inertia")
        .assert_header_missing("Set-Cookie")
        .assert_see("Exemplo Alfa");

    let second = app.get(RANKING).await;
    second
        .assert_ok()
        .assert_header("X-Page-Cache", "HIT")
        .assert_header("Content-Type", "text/html; charset=utf-8")
        .assert_header("Cache-Control", "private, no-cache")
        .assert_header("Vary", "X-Inertia")
        .assert_header_missing("Set-Cookie");

    assert_eq!(first.text(), second.text());
    assert_eq!(ssr.renders(), 1);
}

#[laravel::test]
async fn pages_without_ssr_are_not_stored(app: Application) {
    for _ in 0..2 {
        app.get(RANKING).await.assert_ok().assert_header("X-Page-Cache", "MISS");
    }
}

#[tokio::test]
async fn inertia_visits_never_touch_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    app.get(RANKING).await.assert_header("X-Page-Cache", "MISS");

    let visit = app.get(RANKING).header("X-Inertia", "true").await;
    visit
        .assert_ok()
        .assert_header("X-Inertia", "true")
        .assert_header("Content-Type", "application/json")
        .assert_header_missing("X-Page-Cache");

    app.get(RANKING)
        .await
        .assert_header("X-Page-Cache", "HIT")
        .assert_see("<html");
}

#[tokio::test]
async fn equivalent_urls_share_one_entry() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    app.get(RANKING).await.assert_header("X-Page-Cache", "MISS");

    for path in [
        "/ranking",
        "/ranking?sentido=maior&periodo=2025",
        "/ranking?utm_source=x",
        "/ranking?periodo=1999",
    ] {
        app.get(path).await.assert_header("X-Page-Cache", "HIT");
    }
    assert_eq!(ssr.renders(), 1);
}

#[tokio::test]
async fn one_visitors_parameters_never_reach_another() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();

    app.get("/ranking?utm_source=x")
        .await
        .assert_header("X-Page-Cache", "MISS")
        .assert_dont_see("utm_source");
    app.get("/ranking")
        .await
        .assert_header("X-Page-Cache", "HIT")
        .assert_dont_see("utm_source");
}

#[tokio::test]
async fn different_filters_never_share_content() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    let y2025 = app.get("/ranking?periodo=2025").await;
    let y2026 = app.get("/ranking?periodo=2026").await;
    y2026.assert_header("X-Page-Cache", "MISS");
    assert_ne!(y2025.text(), y2026.text());

    assert_eq!(app.get("/ranking?periodo=2025").await.text(), y2025.text());
    assert_eq!(app.get("/ranking?periodo=2026").await.text(), y2026.text());
}

#[tokio::test]
async fn simultaneous_visits_generate_the_page_once() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    let (first, second, third) = tokio::join!(app.get(RANKING), app.get(RANKING), app.get(RANKING));

    for response in [&first, &second, &third] {
        response.assert_ok().assert_see("Exemplo Alfa");
    }
    assert_eq!(ssr.renders(), 1);
}

#[tokio::test]
async fn a_slow_lock_bypasses_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    let build = app.resolve::<Build>().await;
    let name = format!("lock:{}", cache_key(&build, RANKING));
    let acquired = app
        .scope(async || cache::lock(&name, 1.minute())?.acquire().await)
        .await;
    assert!(acquired.unwrap());

    app.get(RANKING)
        .await
        .assert_ok()
        .assert_header("X-Page-Cache", "BYPASS")
        .assert_see("Exemplo Alfa");
}

#[tokio::test]
async fn a_failing_cache_still_serves_the_page() {
    let ssr = FakeSsr::start().await;
    let app = ssr
        .app()
        .with_env("CACHE_STORE", "database")
        .with_env("DB_CACHE_TABLE", "missing")
        .create();

    app.get(RANKING)
        .await
        .assert_ok()
        .assert_header("X-Page-Cache", "BYPASS")
        .assert_see("Exemplo Alfa");
}

#[tokio::test]
async fn errors_are_not_stored() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    let view = ssr.base_path.join("resources/views/app.html");
    let html = fs::read_to_string(&view).unwrap();

    app.get("/unknown").await.assert_not_found();
    app.get("/unknown")
        .await
        .assert_not_found()
        .assert_header_missing("X-Page-Cache");

    fs::write(&view, "{{ broken(").unwrap();
    app.get(RANKING).await.assert_status(500);
    app.get(RANKING)
        .await
        .assert_status(500)
        .assert_header("X-Page-Cache", "MISS");

    fs::write(&view, html).unwrap();
    app.get(RANKING).await.assert_ok().assert_header("X-Page-Cache", "MISS");
}

#[test]
fn changing_any_deployed_file_changes_the_key() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("build-files");
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let paths = ["manifest.json", "executable", "app.html", "app.js"].map(|name| directory.join(name));
    for path in &paths {
        fs::write(path, "before").unwrap();
    }
    let key = || cache_key(&Build::new(&[], &paths).unwrap(), RANKING);
    let original = key();
    assert_eq!(key(), original);

    for path in &paths {
        fs::write(path, "after").unwrap();
        assert_ne!(key(), original, "{} must change the key", path.display());

        fs::remove_file(path).unwrap();
        assert_ne!(key(), original, "{} must change the key", path.display());

        fs::write(path, "before").unwrap();
        assert_eq!(key(), original);
    }
}

#[tokio::test]
async fn changing_the_name_or_the_locale_changes_the_key() {
    async fn key(name: &str, locale: &str) -> String {
        let app = app::testing::configure()
            .with_env("APP_NAME", name)
            .with_env("APP_LOCALE", locale)
            .create();

        let build = app.resolve::<Build>().await;

        cache_key(&build, RANKING)
    }
    let original = key("Cota Aberta", "pt_BR").await;

    assert_eq!(key("Cota Aberta", "pt_BR").await, original);
    assert_ne!(key("Outro nome", "pt_BR").await, original);
    assert_ne!(key("Cota Aberta", "en").await, original);
}
