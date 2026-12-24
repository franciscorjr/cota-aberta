#[path = "support/chamber.rs"]
mod chamber;

use app::services::ingestion::runs::{self, Run, RunStatus};
use app::services::ingestion::{pipeline, snapshots};
use app::services::site::version::{self, Version};
use chamber::{Row, rows, serve};
use laravel::http::client;
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

fn at(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

async fn ingest(rows: &[Row]) -> Run {
    let _http = serve(&[(2023, rows)]).with("*", 404);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

/// Runs the command with every request to the Chamber failing.
async fn rebuild(app: &Application) -> TestCommandResult {
    let _http = client::fake().with("*", 500);

    app.command("snapshots:rebuild").await
}

/// As if the version on the air came from older rules.
async fn outdate() {
    db::query!("UPDATE snapshots SET calculation = 0")
        .update()
        .await
        .unwrap();
}

async fn on_air() -> Version {
    version::refresh().await.unwrap().unwrap()
}

/// What the version on the air shows for each month.
async fn months() -> Vec<(i32, i32, i64, i64)> {
    db::query!(
        "SELECT deputy_id, month::integer, base_quota_cents, used_cents FROM deputy_months
         WHERE snapshot_id = (SELECT snapshot_id FROM current_snapshot) ORDER BY 1, 2"
    )
    .select_as()
    .await
    .unwrap()
}

#[laravel::test]
async fn a_version_of_the_current_rules_is_left_alone(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    rebuild(&app)
        .await
        .assert_failed()
        .assert_error_output_contains("there is no version with a registry to rebuild");
    ingest(&rows(2023, 100)).await;

    rebuild(&app)
        .await
        .assert_successful()
        .assert_error_output_contains("already follows the current rules");

    app.assert_database_count("snapshots", 1).await;
    app.assert_database_count("ingestion_runs", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_version_is_rebuilt_between_a_rejected_and_a_normal_import(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&rows(2023, 100)).await;
    let (before, shown) = (on_air().await, months().await);
    let imports = snapshots::imports_of(Some(before.snapshot_id)).await?;
    outdate().await;
    // Another month settles in the meantime, but nobody checked it with the Chamber...
    at(&app, "2023-07-02T09:00:00Z");
    assert_eq!(ingest(&rows(2023, 50)).await.status, RunStatus::Rejected);

    at(&app, "2023-07-02T15:00:00Z");
    rebuild(&app).await.assert_successful();

    let after = on_air().await;
    assert!(after.snapshot_id > before.snapshot_id);
    assert_eq!(
        after,
        Version {
            snapshot_id: after.snapshot_id,
            ..before
        }
    );
    assert_eq!(snapshots::imports_of(Some(after.snapshot_id)).await?, imports);
    assert_eq!(months().await, shown);
    app.command("expenses:status")
        .await
        .assert_output_contains("(published, rebuild)");

    at(&app, "2023-07-03T09:00:00Z");
    let run = ingest(&rows(2023, 101)).await;
    assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
    let next = on_air().await;
    assert_eq!(next.run_id, run.id);
    assert_eq!(next.verified_on.to_string(), "2023-07-03");
    assert!(next.settled_until > after.settled_until);
    assert_eq!(ingest(&rows(2023, 101)).await.status, RunStatus::Unchanged);

    Ok(())
}

#[laravel::test]
async fn a_rebuild_waits_for_the_run_in_progress(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&rows(2023, 100)).await;
    outdate().await;
    let run_id = runs::start(None).await?.unwrap();

    rebuild(&app)
        .await
        .assert_failed()
        .assert_error_output_contains("another ingestion run is active");

    assert_eq!(runs::find(run_id).await?.status, RunStatus::Running);
    app.assert_database_count("snapshots", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_failed_rebuild_keeps_the_version(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&rows(2023, 100)).await;
    let before = on_air().await;
    outdate().await;
    db::query!("ALTER TABLE suppliers ADD CONSTRAINT never CHECK (other_name_count < 0) NOT VALID")
        .statement()
        .await?;

    rebuild(&app)
        .await
        .assert_failed()
        .assert_error_output_contains("Nothing was published");

    assert_eq!(on_air().await, before);
    app.assert_database_count("snapshots", 1).await;
    let run = runs::last().await?.unwrap();
    assert_eq!((run.status, run.is_rebuild), (RunStatus::Failed, true));
    assert_eq!(run.reason.as_deref(), Some("unexpected error"));

    // The next run can start...
    db::query!("ALTER TABLE suppliers DROP CONSTRAINT never")
        .statement()
        .await?;
    rebuild(&app).await.assert_successful();

    Ok(())
}
