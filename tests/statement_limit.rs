#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/sessions.rs"]
mod sessions;

use app::config::ingestion::MAX_STATEMENT_SECONDS;
use app::services::ingestion::pipeline::{self, JOB_TIMEOUT_SECONDS, RETRY_AFTER_SECONDS};
use app::services::ingestion::runs::{self, Run, RunStatus};
use app::services::ingestion::snapshots;
use chamber::{Registry, rows, serve_with};
use laravel::db::{self, AssertSqlSafe};
use laravel::storage;
use laravel::time::Timestamp;

async fn ingest(count: usize, registry: &Registry) -> Run {
    let _http = serve_with(&[(2023, &rows(2023, count))], registry);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

async fn on_air() -> i64 {
    snapshots::current().await.unwrap().unwrap().id
}

async fn execute(sql: String) {
    db::default_connection()
        .unwrap()
        .query(AssertSqlSafe(sql))
        .statement()
        .await
        .unwrap();
}

#[test]
fn a_statement_ends_before_its_job_and_the_next_attempt() {
    assert!((MAX_STATEMENT_SECONDS as i64) < JOB_TIMEOUT_SECONDS);
    assert!((MAX_STATEMENT_SECONDS as i64) <= RETRY_AFTER_SECONDS);
}

#[tokio::test]
async fn a_slow_statement_is_cancelled_and_the_version_stays() {
    let app = sessions::committed_app_with("statement_limit", &[("INGESTION_STATEMENT_TIMEOUT", "1")]).await;

    app.scope(async || {
        app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
        let _disk = storage::fake("local").unwrap();
        assert_eq!(ingest(100, &Registry::default()).await.status, RunStatus::Published);
        let version = on_air().await;
        execute(
            "CREATE FUNCTION wait() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN PERFORM pg_sleep(30); RETURN NEW; END $$"
                .into(),
        )
        .await;
        let changed =
            Registry::default().with_events(&[("2023-02-01T12:00", "Exercício"), ("2023-04-10T12:00", "Licença")]);

        // The transactions of the import, the registry and the publication...
        for (table, reason) in [
            (
                "imports",
                "2023: the database failed while recording the import (code 57014)",
            ),
            (
                "registry_imports",
                "the database cancelled a statement that took too long",
            ),
            ("suppliers", "the database cancelled a statement that took too long"),
        ] {
            execute(format!(
                "CREATE TRIGGER slow BEFORE INSERT ON {table} FOR EACH STATEMENT EXECUTE FUNCTION wait()"
            ))
            .await;

            let run = ingest(101, &changed).await;

            assert_eq!(run.status, RunStatus::Failed, "{table}");
            assert_eq!(run.reason.as_deref(), Some(reason), "{table}");
            assert_eq!(on_air().await, version, "{table}");
            let active: Option<i64> = db::query!(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND state <> 'idle' AND pid <> pg_backend_pid()"
            )
            .select_one_as()
            .await
            .unwrap();
            assert_eq!(active, Some(0), "{table}");
            execute(format!("DROP TRIGGER slow ON {table}")).await;
        }

        let run = ingest(101, &changed).await;
        assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
        assert!(on_air().await > version);
    })
    .await;
}
