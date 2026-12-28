#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;
mod support;

use std::fs;
use std::path::PathBuf;

use app::http::middleware::cache_key;
use app::services::build::Build;
use app::services::ingestion::runs::RunStatus;
use app::services::site::sharing::Site;
use app::services::site::version::{self, Version};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use laravel::{cache, db, storage};

use chamber::Registry;
use site::{ANA, expense, ingest, publish};
use support::{FakeSsr, publish_empty};

/// An application with a version on the air, whose pages this server renders.
async fn published(ssr: &FakeSsr) -> Application {
    let app = ssr.app().create();
    app.scope(async || publish_empty().await).await;

    app
}

fn version(snapshot_id: i64, run_id: i64) -> Version {
    let day = date(2026, 12, 24);

    Version {
        snapshot_id,
        registry_import_id: 1,
        run_id,
        verified_on: day,
        covered_until: None,
        calculated_on: day,
        settled_until: Some(date(2026, 8, 1)),
    }
}

const RANKING: &str = "/ranking?periodo=2025&sentido=maior";

#[tokio::test]
async fn the_second_visit_is_served_from_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;

    let first = app.get(RANKING).await;
    first
        .assert_ok()
        .assert_header("X-Page-Cache", "MISS")
        .assert_header("Cache-Control", "private, no-cache")
        .assert_header("Vary", "X-Inertia")
        .assert_header_missing("Set-Cookie")
        .assert_see("compared");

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
    publish_empty().await;
    for _ in 0..2 {
        app.get(RANKING).await.assert_ok().assert_header("X-Page-Cache", "MISS");
    }
}

#[tokio::test]
async fn inertia_visits_never_touch_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;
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
    let app = published(&ssr).await;
    app.get(RANKING).await.assert_header("X-Page-Cache", "MISS");

    for path in [
        "/ranking",
        "/ranking?sentido=maior&periodo=2025",
        "/ranking?utm_source=x",
        "/ranking?periodo=1999",
        "/ranking?pagina=1",
    ] {
        app.get(path).await.assert_header("X-Page-Cache", "HIT");
    }
    assert_eq!(ssr.renders(), 1);
}

#[tokio::test]
async fn addresses_the_page_corrects_are_not_stored() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;

    for path in ["/ranking?partido=ZZZ", "/ranking?pagina=9"] {
        for _ in 0..2 {
            app.get(path)
                .await
                .assert_ok()
                .assert_header("X-Page-Cache", "MISS")
                .assert_dont_see("ZZZ");
        }
    }
    assert_eq!(ssr.renders(), 4);
}

#[tokio::test]
async fn combinations_of_filters_and_names_are_not_stored() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;

    for (path, outcome) in [
        ("/ranking?uf=SP", Some("HIT")),
        ("/ranking?despesa=outras&periodo=57", Some("HIT")),
        ("/ranking?uf=SP&despesa=outras", None),
        ("/ranking?nome=ana", None),
        ("/ranking?de=2025-03&ate=2025-07", None),
        ("/ranking?nome=ana&uf=SP", None),
        ("/?busca=ana", None),
        ("/?busca=a", Some("HIT")),
        ("/?utm_source=x", Some("HIT")),
        ("/metodologia?utm_source=x", Some("HIT")),
        ("/comparar", None),
        ("/comparar?ids=900001,900002", None),
    ] {
        app.get(path).await.assert_ok();
        let second = app.get(path).await;
        assert_eq!(second.header("X-Page-Cache"), outcome, "{path}");
    }
}

#[tokio::test]
async fn only_the_right_address_of_a_deputy_is_stored() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        publish(&app, &Registry::default(), &[expense(ANA, "2023-05", "1000.00", &[])]).await;
        app.get("/fornecedores/12345678000195").await.assert_ok();
        let address = format!("/deputados/{ANA}-deputada-inventada");
        let version = version::current().await.unwrap().unwrap();
        for name in ["uses:57", "uses:2023", "uses:2024", "everyone", "overview"] {
            let key = format!("v{}:{name}", version.snapshot_id);
            assert!(
                cache::has(&key).await.unwrap(),
                "{key} must be ready before the first visit"
            );
        }

        for path in [
            "/deputados/900001-x".to_owned(),
            "/deputados/1-x".to_owned(),
            "/deputados/900001-x?periodo=2023".to_owned(),
            format!("{address}/despesas"),
            format!("{address}/compartilhar"),
            "/fornecedores/12345678000195".to_owned(),
        ] {
            app.get(&path).await;
            let second = app.get(&path).await;
            assert_ne!(second.header("X-Page-Cache"), Some("HIT"), "{path}");
        }
        // The default period has its own entry when it is written, as in every shared link.
        for path in [
            address.clone(),
            format!("{address}?periodo=2023"),
            format!("{address}?periodo=57"),
        ] {
            app.get(&path).await.assert_ok().assert_header("X-Page-Cache", "MISS");
            app.get(format!(
                "{path}{}fbclid=abc&utm_source=rede",
                if path.contains('?') { '&' } else { '?' }
            ))
            .await
            .assert_header("X-Page-Cache", "HIT")
            .assert_dont_see("fbclid")
            .assert_dont_see("utm_source")
            .assert_see(&format!(r#""url":"{path}""#));
        }
        // An invalid period is the page without one, and has no entry of its own.
        app.get(format!("{address}?periodo=1999"))
            .await
            .assert_header("X-Page-Cache", "HIT")
            .assert_see(&format!(r#""url":"{address}""#));
    })
    .await;
}

#[tokio::test]
async fn a_new_version_replaces_the_pages_and_an_unchanged_one_the_date() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let registry = Registry::default();
        let address = format!("/deputados/{ANA}-deputada-inventada");
        let expenses = [expense(ANA, "2023-05", "1000.00", &[])];
        publish(&app, &registry, &expenses).await;
        app.get(&address)
            .await
            .assert_header("X-Page-Cache", "MISS")
            .assert_see("100000");
        app.get(&address)
            .await
            .assert_header("X-Page-Cache", "HIT")
            .assert_see(r#""verifiedOn":"2024-12-24""#);

        let run = ingest(&app, "2024-12-25T09:00:00Z", &registry, &expenses).await;
        assert_eq!(run.status, RunStatus::Unchanged);
        app.get(&address)
            .await
            .assert_header("X-Page-Cache", "MISS")
            .assert_see(r#""verifiedOn":"2024-12-25""#);
        app.get(&address).await.assert_header("X-Page-Cache", "HIT");

        let expenses = [expense(ANA, "2023-05", "1000.01", &[])];
        let run = ingest(&app, "2024-12-26T09:00:00Z", &registry, &expenses).await;
        assert_eq!(run.status, RunStatus::Published);
        app.get(&address)
            .await
            .assert_header("X-Page-Cache", "MISS")
            .assert_see("100001")
            .assert_dont_see("100000");
    })
    .await;
}

#[tokio::test]
async fn one_visitors_parameters_never_reach_another() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;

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
    let app = published(&ssr).await;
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
    let app = published(&ssr).await;
    let (first, second, third) = tokio::join!(app.get(RANKING), app.get(RANKING), app.get(RANKING));

    for response in [&first, &second, &third] {
        response.assert_ok().assert_see("compared");
    }
    assert_eq!(ssr.renders(), 1);
}

#[tokio::test]
async fn a_slow_lock_bypasses_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;
    let build = app.resolve::<Build>().await;
    let version = app.scope(async || version::current().await).await.unwrap().unwrap();
    let name = format!("lock:{}", cache_key(&build, &version, "/ranking"));
    let acquired = app
        .scope(async || cache::lock(&name, 1.minute())?.acquire().await)
        .await;
    assert!(acquired.unwrap());

    app.get(RANKING)
        .await
        .assert_ok()
        .assert_header("X-Page-Cache", "BYPASS")
        .assert_see("compared");
}

#[tokio::test]
async fn a_failing_cache_still_serves_the_page() {
    let ssr = FakeSsr::start().await;
    let app = ssr
        .app()
        .with_env("CACHE_STORE", "database")
        .with_env("DB_CACHE_TABLE", "missing")
        .create();
    app.scope(async || publish_empty().await).await;

    app.get(RANKING)
        .await
        .assert_ok()
        .assert_header("X-Page-Cache", "BYPASS")
        .assert_see("compared");
}

#[tokio::test]
async fn errors_are_not_stored() {
    let ssr = FakeSsr::start().await;
    let app = published(&ssr).await;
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
    let key = || cache_key(&Build::new(&[], &paths).unwrap(), &version(1, 1), RANKING);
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

#[test]
fn a_new_version_and_a_new_run_change_the_key() {
    let build = Build::new(&[], &[]).unwrap();
    let key = |snapshot_id, run_id| cache_key(&build, &version(snapshot_id, run_id), "/");

    assert_eq!(key(7, 9), format!("html:{}:v7:c9:/", build.id));
    assert_ne!(key(7, 9), key(8, 9));
    assert_ne!(key(7, 9), key(7, 10));
}

#[tokio::test]
async fn settings_in_the_pages_change_the_key() {
    // The address of the images changes for the same reasons...
    async fn keys(changes: &[(&str, &str)]) -> [String; 2] {
        let app = app::testing::configure().with_envs(changes.iter().copied()).create();
        let build = app.resolve::<Build>().await;

        app.scope(async || {
            [
                cache_key(&build, &version(1, 1), RANKING),
                Site::current().mark(&build, &version(1, 1)),
            ]
        })
        .await
    }
    let original = keys(&[]).await;

    // An empty setting is the same as none...
    assert_eq!(keys(&[("SITE_OWNER", ""), ("CONTACT_EMAIL", " ")]).await, original);
    for change in [
        ("APP_NAME", "Outro nome"),
        ("APP_LOCALE", "en"),
        ("APP_URL", "https://outro.example"),
        ("SITE_OWNER", "Responsável Inventado"),
        ("CONTACT_EMAIL", "contato@example.com"),
        ("MCP_ENABLED", "false"),
    ] {
        let [page, image] = keys(&[change]).await;
        assert_ne!(page, original[0], "{change:?}");
        assert_ne!(image, original[1], "{change:?}");
    }
}

/// The database, and the pages in it, outlive the settings of a deploy.
#[tokio::test]
async fn the_home_page_never_keeps_an_address_that_changed() {
    /// Each application of a test has a version of its own, but a deploy keeps the one on the air...
    async fn version_in_key() -> String {
        let version = version::current().await.unwrap().unwrap();

        format!(":v{}:c{}:", version.snapshot_id, version.run_id)
    }
    let ssr = FakeSsr::start().await;
    let start = async |settings: &[(&str, &str)]| {
        let app = ssr
            .app()
            .with_env("CACHE_STORE", "database")
            .with_env("APP_URL", "https://antigo.example")
            .with_envs(settings.iter().copied())
            .create();
        app.scope(async || publish_empty().await).await;

        app
    };
    let old = "https://antigo.example/mcp";
    let new = "https://novo.example/mcp";

    let before = start(&[]).await;
    before
        .get("/")
        .await
        .assert_header("X-Page-Cache", "MISS")
        .assert_see(old);
    let (key, value, expiration): (String, String, String) = before
        .scope(async || {
            let (key, value, expiration): (String, String, String) =
                db::query!("SELECT key, value, expiration::text FROM cache WHERE key LIKE '%html:%'")
                    .select_one_as()
                    .await
                    .unwrap()
                    .unwrap();

            (key.replace(&version_in_key().await, ":version:"), value, expiration)
        })
        .await;
    assert!(key.contains(":version:"), "{key}");

    for (settings, outcome, shown) in [
        (&[][..], "HIT", Some(old)),
        (&[("MCP_ENABLED", "false")], "MISS", None),
        (&[("APP_URL", "https://novo.example")], "MISS", Some(new)),
    ] {
        let after = start(settings).await;
        after
            .scope(async || {
                let key = key.replace(":version:", &version_in_key().await);
                db::query!(
                    "INSERT INTO cache (key, value, expiration) VALUES ({key}, {value}, {expiration}::text::timestamp)"
                )
                .insert()
                .await
                .unwrap();
            })
            .await;

        let page = after.get("/").await;
        page.assert_ok().assert_header("X-Page-Cache", outcome);
        for address in [old, new] {
            assert_eq!(
                page.text().contains(address),
                shown == Some(address),
                "{settings:?} {address}"
            );
        }
    }
}
