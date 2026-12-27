#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Once};
use std::time::Duration;

use laravel::Application;
use laravel::axum::routing::post;
use laravel::axum::{self, Json, Router};
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::json;
use serde_json::Value;

/// Puts a version without any deputy on the air.
pub async fn publish_empty() {
    laravel::db::query!(
        "WITH run AS (
             INSERT INTO ingestion_runs (status, started_at, finished_at)
             VALUES ('published', '2026-12-24T09:00:00Z', '2026-12-24T09:01:00Z') RETURNING id
         ), registry AS (
             INSERT INTO registry_imports (sha256, deputy_count, event_count, archive_path, status, collected_at)
             VALUES ('', 0, 0, '', 'ready', '2026-12-24T09:00:00Z') RETURNING id
         )
         INSERT INTO snapshots (run_id, published_at, registry_import_id, settled_until, calculated_on)
         SELECT run.id, '2026-12-24T09:01:00Z', registry.id, '2026-08-01', '2026-12-24' FROM run, registry"
    )
    .insert()
    .await
    .unwrap();
    laravel::db::query!("UPDATE current_snapshot SET snapshot_id = (SELECT max(id) FROM snapshots)")
        .update()
        .await
        .unwrap();
}

/// An application whose pages are the ones of production, even while a developer runs Vite.
pub fn without_vite_server() -> Application {
    without_vite_server_and(&[])
}

pub fn without_vite_server_and(settings: &[(&'static str, &str)]) -> Application {
    let base_path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("without-vite-server");
    // The tests of a file run together, and none may read a view while another writes it...
    static COPY: Once = Once::new();
    COPY.call_once(|| copy_views(&base_path));

    settings
        .iter()
        .fold(app::testing::configure(), |app, (name, value)| {
            app.with_env(*name, *value)
        })
        .with_env("APP_BASE_PATH", base_path.to_string_lossy())
        .with_env("APP_DEBUG", "false")
        .create()
}

fn copy_views(base_path: &Path) {
    fs::create_dir_all(base_path.join("public")).unwrap();
    let views = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/views");
    copy_directory(&views, &base_path.join("resources/views"));
}

fn copy_directory(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            fs::write(target, fs::read(entry.path()).unwrap()).unwrap();
        }
    }
}

/// Stands in for the Inertia SSR server, on its own port and application directory.
pub struct FakeSsr {
    pub base_path: PathBuf,
    renders: Arc<AtomicUsize>,
}

impl FakeSsr {
    pub async fn start() -> Self {
        let renders = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&renders);
        let router = Router::new().route(
            "/__inertia_ssr",
            post(async move |Json(page): Json<Value>| {
                counter.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(50)).await;

                Json(json!({ "head": [], "body": format!("<div id=\"app\">{page}</div>") }))
            }),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let base_path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("ssr-{port}"));
        let _ = fs::remove_dir_all(&base_path);
        copy_views(&base_path);
        fs::write(base_path.join("public/hot"), format!("http://127.0.0.1:{port}")).unwrap();

        Self { base_path, renders }
    }

    /// An application whose pages this server renders.
    pub fn app(&self) -> ApplicationBuilder {
        app::testing::configure()
            .with_env("INERTIA_SSR", "true")
            .with_env("APP_BASE_PATH", self.base_path.to_string_lossy())
    }

    pub fn renders(&self) -> usize {
        self.renders.load(Ordering::SeqCst)
    }
}

impl Drop for FakeSsr {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base_path);
    }
}
