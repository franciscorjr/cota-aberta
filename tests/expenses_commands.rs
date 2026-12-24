#[path = "support/chamber.rs"]
mod chamber;

use app::jobs::import_year::ImportYear;
use app::services::ingestion::runs;
use chamber::{Row, rows, serve};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, queue, storage};

fn in_2023(app: &Application) {
    app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
}

async fn import(app: &Application, rows: &[Row], options: &str) -> laravel::Result<runs::Run> {
    let _http = serve(&[(2023, rows)]);
    app.command(&format!("expenses:import {options}")).await;

    Ok(runs::last().await?.unwrap())
}

#[laravel::test]
async fn importing_only_queues_the_jobs(app: Application) {
    in_2023(&app);
    let jobs = queue::fake();

    app.command("expenses:import")
        .await
        .assert_successful()
        .assert_error_output_contains("Started ingestion run");
    app.command("expenses:import").await.assert_failed();

    jobs.assert_pushed_times::<ImportYear>(1);
}

#[laravel::test]
async fn a_checked_variation_is_accepted_with_its_reason(app: Application) -> laravel::Result<()> {
    in_2023(&app);
    let _disk = storage::fake("local")?;
    import(&app, &rows(2023, 100), "").await?;
    let rejected = import(&app, &rows(2023, 50), "").await?;
    assert_eq!(rejected.status.as_str(), "rejected");

    let run = import(
        &app,
        &rows(2023, 50),
        "--accept-variation=2023 --reason='Checked by hand'",
    )
    .await?;

    assert_eq!(run.status.as_str(), "published");
    assert_eq!(run.accepted_year, Some(2023));
    assert_eq!(run.accepted_reason.as_deref(), Some("Checked by hand"));
    let accepted = run.accepted_csv_sha256;
    app.assert_database_has("imports", json!({ "status": "ready", "csv_sha256": accepted }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_accepted_variation_never_covers_another_file(app: Application) -> laravel::Result<()> {
    in_2023(&app);
    let _disk = storage::fake("local")?;
    import(&app, &rows(2023, 100), "").await?;
    import(&app, &rows(2023, 50), "").await?;

    let run = import(&app, &rows(2023, 40), "--accept-variation=2023 --reason=checked").await?;

    assert_eq!(run.status.as_str(), "rejected");
    assert!(run.reason.unwrap().contains("type 3 fell from 100 to 40 rows"));

    Ok(())
}

#[laravel::test]
async fn there_must_be_a_variation_to_accept(app: Application) -> laravel::Result<()> {
    in_2023(&app);
    let _disk = storage::fake("local")?;
    let accept = "expenses:import --accept-variation=2023 --reason=checked";

    // Nothing was rejected...
    app.command(accept)
        .await
        .assert_failed()
        .assert_error_output_contains("wasn't rejected for its variation");
    app.assert_database_empty("ingestion_runs").await;

    // ...and then the last rejection has another cause.
    import(&app, &rows(2023, 100), "").await?;
    import(&app, &rows(2023, 50), "").await?;
    import(&app, &rows(2022, 100), "").await?;
    app.command(accept).await.assert_failed();
    app.assert_database_count("ingestion_runs", 3).await;

    Ok(())
}

#[laravel::test]
async fn a_variation_needs_a_reason(app: Application) {
    for options in [
        "--accept-variation=2023",
        "--accept-variation=2023 --reason=''",
        "--reason=checked",
    ] {
        app.command(&format!("expenses:import {options}")).await.assert_failed();
    }
    app.assert_database_empty("ingestion_runs").await;
}

#[laravel::test]
async fn the_status_shows_the_version_and_the_last_run(app: Application) -> laravel::Result<()> {
    in_2023(&app);
    let _disk = storage::fake("local")?;
    app.command("expenses:status")
        .await
        .assert_successful()
        .assert_output_contains("No version has been published yet.")
        .assert_output_contains("No ingestion run yet.");

    import(&app, &rows(2023, 100), "").await?;
    import(&app, &rows(2023, 50), "").await?;

    app.command("expenses:status")
        .await
        .assert_successful()
        .assert_output_contains("published at 2023-06-01")
        .assert_output_contains("10050.00")
        .assert_output_contains("(rejected)")
        .assert_output_contains("Reason: 2023: the file was rejected: type 3 fell from 100 to 50 rows");
    let published: i64 = db::query!("SELECT count(*) FROM snapshots")
        .select_one_as()
        .await?
        .unwrap();
    assert_eq!(published, 1);

    Ok(())
}

#[laravel::test]
async fn the_import_is_scheduled_daily(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("expenses:import")
        .assert_output_contains("0 9 * * *");
}
