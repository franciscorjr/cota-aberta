use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

/// Only the local file, for the tests that choose everything else. Whatever that file has, no test may
/// reach the real AI, so none may call `for_testing` without this.
pub fn without_ai() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("ANTHROPIC_API_KEY", ""), ("ASK_MODE", "off")])
}

pub fn configure() -> ApplicationBuilder {
    without_ai()
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_LOCALE", "pt_BR"),
            ("APP_NAME", "Linceu Parlamentar"),
            ("APP_URL", "http://localhost"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("CONTACT_EMAIL", ""),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SITE_OWNER", ""),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
