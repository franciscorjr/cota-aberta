#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/sessions.rs"]
mod sessions;

use app::jobs::import_year::ImportYear;
use app::jobs::publish_snapshot::PublishSnapshot;
use app::jobs::registry::{CloseRegistry, CollectRoles, ListDeputies};
use app::services::ingestion::errors::ImportError;
use app::services::ingestion::pipeline::{self, JOB_TRIES, StartError, worst_case_seconds};
use app::services::ingestion::runs::{
    self, AcceptedVariation, Alert, Run, RunNotActive, RunStatus, STALE_AFTER_MINUTES,
};
use app::services::ingestion::snapshots::{self, YearNotImported};
use chamber::{Row, row, rows, serve, url};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, queue, storage};

const YEARS: [i32; 4] = [2023, 2024, 2025, 2026];

fn at(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

async fn number(sql: &'static str) -> i64 {
    db::default_connection()
        .unwrap()
        .query(sql)
        .select_one_as()
        .await
        .unwrap()
        .unwrap()
}

/// Runs an ingestion with these files and returns how it ended.
async fn ingest(files: &[(i32, &[Row])]) -> Run {
    ingest_accepting(files, None).await
}

async fn ingest_accepting(files: &[(i32, &[Row])], accepted: Option<AcceptedVariation>) -> Run {
    let _http = serve(files).with("*", 404);
    let _ = pipeline::start(accepted).await;
    let run_id = number("SELECT max(id) FROM ingestion_runs").await;

    runs::find(run_id).await.unwrap()
}

/// The rows of each year on the air.
async fn on_air() -> Vec<(i32, i32)> {
    let snapshot: Option<i64> = db::query!("SELECT snapshot_id FROM current_snapshot")
        .select_one_as::<Option<i64>>()
        .await
        .unwrap()
        .flatten();
    let mut years = Vec::new();
    for import in snapshots::imports_of(snapshot).await.unwrap() {
        years.push((
            import.year,
            snapshots::current_totals(import.year).await.unwrap().unwrap().rows,
        ));
    }

    years
}

#[laravel::test]
async fn four_years_are_published_together_and_only_once(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;
    let files = YEARS.map(|year| (year, rows(year, 3)));
    let files = files.each_ref().map(|(year, rows)| (*year, rows.as_slice()));

    let first = ingest(&files).await;
    let second = ingest(&files).await;

    assert_eq!(first.status, RunStatus::Published);
    assert_eq!(first.alerts, []);
    assert_eq!(second.status, RunStatus::Unchanged);
    assert!(second.finished_at.is_some());
    assert_eq!(on_air().await, YEARS.map(|year| (year, 3)));
    app.assert_database_count("snapshots", 1).await;
    app.assert_database_count("imports", 4).await;
    app.assert_database_count("expenses", 12).await;

    Ok(())
}

#[laravel::test]
async fn a_change_in_one_year_reuses_the_others(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;
    let base = YEARS.map(|year| (year, rows(year, 3)));
    let mut files = base.each_ref().map(|(year, rows)| (*year, rows.as_slice()));
    ingest(&files).await;
    let more = rows(2026, 5);
    files[3].1 = &more;

    let run = ingest(&files).await;

    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(on_air().await, [(2023, 3), (2024, 3), (2025, 3), (2026, 5)]);
    app.assert_database_count("snapshots", 2).await;
    app.assert_database_count("imports", 5).await;

    Ok(())
}

#[laravel::test]
async fn a_rejected_file_keeps_the_previous_version(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;
    let base = YEARS.map(|year| (year, rows(year, 3)));
    let mut files = base.each_ref().map(|(year, rows)| (*year, rows.as_slice()));
    ingest(&files).await;
    let mut changed = rows(2023, 2);
    changed.push(row(&[("numAno", "2023"), ("txtNumero", "NF-2")]));
    let broken = [row(&[("numAno", "2024"), ("numMes", "13")])];
    files[0].1 = &changed;
    files[1].1 = &broken;

    let run = ingest(&files).await;

    assert_eq!(run.status, RunStatus::Rejected);
    assert_eq!(
        run.reason.as_deref(),
        Some("2024: the file was rejected: row 1, column numMes: not a month")
    );
    assert_eq!(on_air().await, YEARS.map(|year| (year, 3)));
    app.assert_database_count("snapshots", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_failed_download_keeps_the_previous_version(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;
    let base = YEARS.map(|year| (year, rows(year, 3)));
    let files = base.each_ref().map(|(year, rows)| (*year, rows.as_slice()));
    ingest(&files).await;

    let run = ingest(&files[..3]).await;

    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(
        run.reason.as_deref(),
        Some("2026: the Chamber answered with status 404")
    );
    assert_eq!(on_air().await, YEARS.map(|year| (year, 3)));

    Ok(())
}

/// Publishes 2025 with 100 rows of R$ 100.50 next to the other years, then tries another file.
async fn replace_2025(replacement: &[Row], accept: impl Fn(&str) -> Option<String>) -> Run {
    let mut base = YEARS.map(|year| (year, rows(year, 3)));
    base[2].1 = rows(2025, 100);
    let mut files = base.each_ref().map(|(year, rows)| (*year, rows.as_slice()));
    ingest(&files).await;
    files[2].1 = replacement;
    let first = ingest(&files).await;

    let rejected: Option<String> =
        db::query!("SELECT csv_sha256 FROM imports WHERE status = 'rejected' ORDER BY id DESC LIMIT 1")
            .select_one_as()
            .await
            .unwrap();
    match rejected.as_deref().and_then(accept) {
        Some(csv_sha256) => {
            let accepted = AcceptedVariation {
                year: 2025,
                reason: "checked".into(),
                csv_sha256,
            };
            ingest_accepting(&files, Some(accepted)).await
        }
        None => first,
    }
}

#[laravel::test]
async fn a_year_may_lose_up_to_two_percent_of_its_rows(app: Application) -> laravel::Result<()> {
    // 2025 isn't closed yet, so its total may change...
    at(&app, "2026-03-30T09:00:00Z");
    let _disk = storage::fake("local")?;

    assert_eq!(
        replace_2025(&rows(2025, 98), |_| None).await.status,
        RunStatus::Published
    );
    let run = replace_2025(&rows(2025, 95), |_| None).await;

    assert_eq!(run.status, RunStatus::Rejected);
    assert!(
        run.reason
            .unwrap()
            .ends_with("the rows fell from 100 to 95, more than 2%")
    );
    app.assert_database_has("imports", json!({ "rejected_rule": "row_drop" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_total_of_a_closed_year_may_change_by_one_percent(app: Application) -> laravel::Result<()> {
    at(&app, "2026-03-31T09:00:00Z");
    let _disk = storage::fake("local")?;

    let run = replace_2025(&rows(2025, 101), |_| None).await;
    assert_eq!(run.status, RunStatus::Published);

    let run = replace_2025(&rows(2025, 103), |_| None).await;
    assert_eq!(run.status, RunStatus::Rejected);
    app.assert_database_has("imports", json!({ "rejected_rule": "total_change" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_total_of_an_open_year_may_change_freely(app: Application) -> laravel::Result<()> {
    at(&app, "2026-03-30T09:00:00Z");
    let _disk = storage::fake("local")?;

    assert_eq!(
        replace_2025(&rows(2025, 200), |_| None).await.status,
        RunStatus::Published
    );

    Ok(())
}

#[laravel::test]
async fn an_accepted_variation_covers_only_the_accepted_file(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;

    let run = replace_2025(&rows(2025, 50), |_| Some("0".repeat(64))).await;
    assert_eq!(run.status, RunStatus::Rejected);

    let run = replace_2025(&rows(2025, 50), |rejected| Some(rejected.to_owned())).await;
    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(on_air().await[2], (2025, 50));

    Ok(())
}

#[laravel::test]
async fn an_accepted_variation_never_skips_the_other_rules(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let _disk = storage::fake("local")?;

    let run = replace_2025(&[], |rejected| Some(rejected.to_owned())).await;

    assert_eq!(run.status, RunStatus::Rejected);
    assert!(run.reason.unwrap().ends_with("the file has no rows"));

    Ok(())
}

/// Rows of a year of each of these expense types.
fn typed(year: &str, counts: &[(&str, usize)]) -> Vec<Row> {
    counts
        .iter()
        .flat_map(|(code, count)| vec![row(&[("numAno", year), ("numSubCota", code)]); *count])
        .collect()
}

#[laravel::test]
async fn an_expense_type_never_disappears_unnoticed(app: Application) -> laravel::Result<()> {
    at(&app, "2025-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    // The other types are so many that the year as a whole hardly changes...
    let before = [("3", 2_000), ("998", 100), ("996", 10), ("9", 99), ("8", 9)];
    let others = [2023, 2024].map(|year| (year, rows(year, 3)));
    let ingest_2025 = async |counts: &[(&str, usize)], accepted| {
        let rows = typed("2025", counts);
        let mut files: Vec<_> = others.iter().map(|(year, rows)| (*year, rows.as_slice())).collect();
        files.push((2025, &rows));

        ingest_accepting(&files, accepted).await
    };
    assert_eq!(ingest_2025(&before, None).await.status, RunStatus::Published);

    for (after, reason) in [
        (
            vec![("3", 2_030), ("998", 79), ("996", 10), ("9", 99), ("8", 9)],
            "type 998 fell from 100 to 79 rows",
        ),
        (
            vec![("3", 2_100), ("998", 100), ("9", 99), ("8", 9)],
            "type 996 fell from 10 to 0 rows",
        ),
        (
            vec![("3", 2_200), ("9", 99)],
            "type 996 fell from 10 to 0 rows, type 998 fell from 100 to 0 rows",
        ),
    ] {
        let run = ingest_2025(&after, None).await;

        assert_eq!(run.status, RunStatus::Rejected);
        assert_eq!(run.reason, Some(format!("2025: the file was rejected: {reason}")));
        assert_eq!(on_air().await[2], (2025, 2_218));
    }
    app.assert_database_has("imports", json!({ "rejected_rule": "type_drop" }))
        .await;

    // The last rejected file may be accepted after somebody checked it, and no other one.
    let accepted = pipeline::accept_variation(2025, "checked".into()).await?;
    let run = ingest_2025(&[("3", 2_201), ("9", 99)], Some(accepted)).await;
    assert_eq!(run.status, RunStatus::Rejected);
    let accepted = pipeline::accept_variation(2025, "checked".into()).await?;
    let run = ingest_2025(&[("3", 2_201), ("9", 99)], Some(accepted)).await;
    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(run.accepted_reason.as_deref(), Some("checked"));

    Ok(())
}

#[laravel::test]
async fn small_changes_in_the_expense_types_are_published(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&[(2023, &typed("2023", &[("3", 2_000), ("998", 100), ("9", 99), ("8", 9)]))]).await;

    let run = ingest(&[(2023, &typed("2023", &[("3", 2_100), ("998", 80), ("9", 1)]))]).await;

    assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
    assert_eq!(
        run.alerts,
        [Alert::MissingType {
            year: 2023,
            code: 8,
            rows: 9
        }]
    );
    assert_eq!(run.alerts[0].to_string(), "2023: type 8 fell from 9 to 0 rows");

    Ok(())
}

#[laravel::test]
async fn an_unknown_category_is_published_with_an_alert(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;

    let run = ingest(&[(2023, &[row(&[("numAno", "2023"), ("numSubCota", "777")])])]).await;

    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(
        run.alerts,
        [Alert::UnknownCategories {
            year: 2023,
            codes: vec![777]
        }]
    );

    Ok(())
}

#[laravel::test]
async fn a_new_year_may_be_missing_only_in_january(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let base = YEARS.map(|year| (year, rows(year, 3)));
    let mut files: Vec<_> = base.iter().map(|(year, rows)| (*year, rows.as_slice())).collect();

    at(&app, "2027-02-01T09:00:00Z");
    assert_eq!(ingest(&files).await.status, RunStatus::Failed);

    at(&app, "2027-01-31T09:00:00Z");
    let run = ingest(&files).await;
    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(run.alerts, [Alert::MissingFile { year: 2027 }]);
    assert_eq!(on_air().await.len(), 4);

    // Another year is never optional.
    assert_eq!(ingest(&files[1..]).await.status, RunStatus::Failed);

    // Once published, the new year can't disappear again.
    files.push((2027, &[]));
    let run = ingest(&files).await;
    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(run.alerts, [Alert::EmptyFile { year: 2027 }]);
    files.pop();
    assert_eq!(ingest(&files).await.status, RunStatus::Failed);
    assert_eq!(on_air().await.len(), 5);

    Ok(())
}

#[laravel::test]
async fn an_empty_file_is_rejected_outside_january(app: Application) -> laravel::Result<()> {
    at(&app, "2023-02-01T09:00:00Z");
    let _disk = storage::fake("local")?;

    assert_eq!(ingest(&[(2023, &[])]).await.status, RunStatus::Rejected);
    app.assert_database_has("imports", json!({ "rejected_rule": "empty" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn cleanup_keeps_three_versions_and_every_original(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let disk = storage::fake("local")?;

    for count in 1..=5 {
        let run = ingest(&[(2023, &rows(2023, count))]).await;
        assert_eq!(run.status, RunStatus::Published);
        assert_eq!(run.alerts, []);
    }

    let kept: Vec<i32> = db::query!("SELECT row_count FROM imports WHERE status = 'ready' ORDER BY id")
        .select_as()
        .await?;
    assert_eq!(kept, [3, 4, 5]);
    app.assert_database_count("expenses", 12).await;
    let originals: Vec<String> = db::query!("SELECT archive_path FROM imports").select_as().await?;
    assert_eq!(originals.len(), 5);
    for original in originals {
        disk.assert_exists(&original).await;
    }

    // A file whose rows were removed is loaded again if the Chamber goes back to it. Its drop is
    // accepted here, because this year is small.
    let first: Option<String> = db::query!("SELECT csv_sha256 FROM imports WHERE row_count = 1")
        .select_one_as()
        .await?;
    let accepted = AcceptedVariation {
        year: 2023,
        reason: "checked".into(),
        csv_sha256: first.unwrap(),
    };
    let run = ingest_accepting(&[(2023, &rows(2023, 1))], Some(accepted)).await;
    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(on_air().await, [(2023, 1)]);
    app.assert_database_count("imports", 6).await;

    Ok(())
}

#[tokio::test]
async fn a_failed_cleanup_only_raises_an_alert() {
    let app = sessions::committed_app("cleanup").await;
    at(&app, "2023-06-01T09:00:00Z");

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        for count in 1..=3 {
            ingest(&[(2023, &rows(2023, count))]).await;
        }
        let mut reader = db::begin().await.unwrap();
        reader
            .query("SELECT count(*) FROM expenses")
            .select_one()
            .await
            .unwrap();

        let run = ingest(&[(2023, &rows(2023, 4))]).await;

        assert_eq!(run.status, RunStatus::Published);
        assert!(matches!(run.alerts[..], [Alert::CleanupFailed { .. }]));
        assert_eq!(on_air().await, [(2023, 4)]);
        reader.rollback().await.unwrap();

        // The next run removes them, even without a new version.
        let run = ingest(&[(2023, &rows(2023, 4))]).await;
        assert_eq!(run.status, RunStatus::Unchanged);
        assert_eq!(run.alerts, []);
        assert_eq!(number("SELECT count(*) FROM imports WHERE status = 'pruned'").await, 1);
    })
    .await;
}

#[tokio::test]
async fn an_expired_run_never_publishes() {
    let app = sessions::committed_app("expired_publish").await;
    at(&app, "2023-06-01T09:00:00Z");

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let _http = serve(&[(2023, &rows(2023, 3))]);
        let run_id = runs::start(None).await.unwrap().unwrap();
        app.job(ImportYear { run_id, year: 2023 }).await.assert_succeeded();
        app.travel((STALE_AFTER_MINUTES + 1).minutes());

        // Another session is ending the run, so the publication is already waiting for it...
        let mut session = db::begin().await.unwrap();
        session
            .query("SELECT id FROM ingestion_runs WHERE status = 'running' FOR UPDATE")
            .select()
            .await
            .unwrap();
        let publish = app.job(PublishSnapshot { run_id });
        let expire = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            session
                .query("UPDATE ingestion_runs SET status = 'failed'")
                .update()
                .await
                .unwrap();
            session.commit().await.unwrap();
        };
        let (result, ()) = tokio::join!(publish, expire);

        result.assert_failed_with::<RunNotActive>();
        assert_eq!(number("SELECT count(*) FROM snapshots").await, 0);
        assert_eq!(runs::find(run_id).await.unwrap().status, RunStatus::Failed);
        assert!(on_air().await.is_empty());
    })
    .await;
}

#[laravel::test]
async fn publishing_needs_every_expected_year(app: Application) -> laravel::Result<()> {
    at(&app, "2024-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2023, &rows(2023, 3))]);
    let run_id = runs::start(None).await?.unwrap();
    app.job(ImportYear { run_id, year: 2023 }).await.assert_succeeded();

    app.job(PublishSnapshot { run_id })
        .await
        .assert_failed_with::<YearNotImported>();

    Ok(())
}

#[laravel::test]
async fn repeating_a_finished_publication_changes_nothing(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let run = ingest(&[(2023, &rows(2023, 3))]).await;

    app.job(PublishSnapshot { run_id: run.id }).await.assert_succeeded();

    app.assert_database_count("snapshots", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_years_are_chained_before_the_publication(app: Application) -> laravel::Result<()> {
    at(&app, "2026-12-23T09:00:00Z");
    let jobs = queue::fake();

    pipeline::start(None).await?;
    let error = pipeline::start(None).await.unwrap_err();

    jobs.assert_chained::<(
        ImportYear,
        ImportYear,
        ImportYear,
        ImportYear,
        ListDeputies,
        CollectRoles,
        CloseRegistry,
        PublishSnapshot,
    )>();
    assert!(matches!(error.downcast_ref(), Some(StartError::AlreadyRunning)));

    Ok(())
}

fn production() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_ENV", "production")
        .with_env("CACHE_STORE", "memory")
        .create()
}

#[laravel::test(app = production)]
async fn production_never_archives_to_a_local_disk(_app: Application) {
    let jobs = queue::fake();

    let error = pipeline::start(None).await.unwrap_err();

    assert!(matches!(error.downcast_ref(), Some(StartError::LocalDisk)));
    jobs.assert_nothing_pushed();
}

#[test]
fn a_run_ends_before_it_is_considered_stale() {
    assert_eq!(JOB_TRIES, 2);
    // Today: 649 deputies make five parts...
    assert_eq!(worst_case_seconds(4, 5), 49 * 60 + 50);
    // ...and 2027 may have up to 1,050, in seven.
    assert_eq!(worst_case_seconds(5, 7), 61 * 60 + 20);
    assert!(worst_case_seconds(5, 7) < STALE_AFTER_MINUTES * 60);
}

#[laravel::test]
async fn unavailable_servers_fail_the_run(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _http = client::fake().with(&url(2023), 503);

    let error = pipeline::start(None).await.unwrap_err();

    assert!(matches!(
        error.downcast_ref(),
        Some(ImportError::Status { status: 503, .. })
    ));
    app.assert_database_has("ingestion_runs", json!({ "status": "failed" }))
        .await;

    Ok(())
}
