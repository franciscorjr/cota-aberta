#![allow(dead_code)]

use laravel::testing::prelude::*;

/// An application whose writes are committed, for tests that need more than one database session.
/// Each name gets its own database, which is rebuilt every time.
pub async fn committed_app(name: &str) -> Application {
    committed_app_with(name, &[]).await
}

pub async fn committed_app_with(name: &str, envs: &[(&str, &str)]) -> Application {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://postgres@127.0.0.1/laravel".into());
    let (server, _) = url.rsplit_once('/').unwrap();
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
        ])
        .with_env("QUEUE_CONNECTION", "sync")
        .with_env("OTEL_SDK_DISABLED", "true")
        .with_env("DATABASE_URL", format!("{server}/laravel_sessions_{name}"))
        .with_envs(envs.iter().copied())
        .create();
    app.command("migrate:fresh --force").await.assert_successful();

    app
}
