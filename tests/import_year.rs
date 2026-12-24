#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/sessions.rs"]
mod sessions;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use app::jobs::import_year::ImportYear;
use app::services::ingestion::chamber::within_limit;
use app::services::ingestion::errors::{ImportError, Rule};
use app::services::ingestion::reader::{BLOCK_ROWS, digest_csv, read_expenses};
use app::services::ingestion::runs::{self, RunNotActive};
use chamber::{csv, header, row, rows, serve, url, zip, zip_of};
use laravel::http::client;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::{db, queue};

async fn count(sql: &'static str) -> i64 {
    db::default_connection()
        .unwrap()
        .query(sql)
        .select_one_as()
        .await
        .unwrap()
        .unwrap()
}

async fn text(sql: &'static str) -> String {
    db::default_connection()
        .unwrap()
        .query(sql)
        .select_one_as()
        .await
        .unwrap()
        .unwrap()
}

/// The names of the tables that hold imported rows, attached or not.
async fn partitions() -> i64 {
    count("SELECT count(*) FROM pg_class WHERE relkind = 'r' AND relname ~ '^expenses_[0-9]+$'").await
}

fn rule_broken_by(csv: &str) -> (Rule, String) {
    let rejection = read_expenses(&zip(csv), 2025, |_| true).unwrap_err();

    (rejection.rule, rejection.detail)
}

#[laravel::test]
async fn a_year_is_downloaded_archived_and_stored(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _http = serve(&[(2025, &rows(2025, BLOCK_ROWS * 2 + 1))]);
    let run_id = runs::start(None).await?.unwrap();

    app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();

    app.assert_database_has(
        "imports",
        json!({ "year": 2025, "status": "ready", "row_count": 2001, "used_cents": 20_110_050 }),
    )
    .await;
    app.assert_database_count("expenses", 2001).await;
    app.assert_database_has("ingestion_run_imports", json!({ "run_id": run_id, "year": 2025 }))
        .await;
    disk.assert_exists(&text("SELECT archive_path FROM imports").await)
        .await;
    assert_eq!(
        text("SELECT archive_path FROM imports").await,
        text("SELECT 'chamber/expenses/2025/' || csv_sha256 || '.zip' FROM imports").await
    );
    // The key and both indexes were attached instead of being built again.
    assert_eq!(
        count(
            "SELECT count(*) FROM pg_inherits JOIN pg_index ON indexrelid = inhparent
             WHERE indrelid = 'expenses'::regclass"
        )
        .await,
        3
    );

    Ok(())
}

#[laravel::test]
async fn the_format_of_the_chamber_is_understood(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = serve(&[(
        2025,
        &[row(&[
            ("ideCadastro", ""),
            ("sgUF", "NA"),
            ("datEmissao", ""),
            ("vlrGlosa", ""),
            ("txtTrecho", "AAA/BBB\nBBB/AAA"),
            ("ideDocumento", "0A1B2C3D-0000-4000-8000-00000000ABCD"),
            ("urlDocumento", ""),
            ("vlrDocumento", "-1234.5"),
            ("vlrLiquido", "-1234.5"),
        ])],
    )]);
    let run_id = runs::start(None).await?.unwrap();

    app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();

    app.assert_database_has(
        "expenses",
        json!({
            "row_number": 1,
            "deputy_id": null,
            "holder_name": "Deputada Inventada",
            "state": "NA",
            "issued_at": null,
            "rejected_cents": null,
            "refunded_cents": null,
            "document_cents": -123_450,
            "used_cents": -123_450,
            "route": "AAA/BBB\nBBB/AAA",
            "supplier_document": "12345678000195",
            "source_document_id": "0A1B2C3D-0000-4000-8000-00000000ABCD",
            "source_url": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_alphanumeric_cnpj_is_stored_without_punctuation(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2025, &[row(&[("txtCNPJCPF", "12.ABC.345/01DE-35")])])]);
    let run_id = runs::start(None).await?.unwrap();

    app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();

    app.assert_database_has("expenses", json!({ "supplier_document": "12ABC34501DE35" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn identical_rows_are_stored_and_counted_twice(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2025, &rows(2025, 2))]);
    let run_id = runs::start(None).await?.unwrap();

    app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();

    app.assert_database_count("expenses", 2).await;
    app.assert_database_has("imports", json!({ "used_cents": 20_100 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn importing_the_same_file_again_creates_nothing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2025, &rows(2025, 3))]);
    let run_id = runs::start(None).await?.unwrap();

    for _ in 0..2 {
        app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();
    }

    app.assert_database_count("imports", 1).await;
    app.assert_database_count("ingestion_run_imports", 1).await;
    app.assert_database_count("expenses", 3).await;
    assert_eq!(partitions().await, 1);

    Ok(())
}

#[laravel::test]
async fn an_error_in_the_last_block_leaves_nothing_behind(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let mut entries = rows(2025, BLOCK_ROWS * 3);
    entries.push(row(&[("vlrLiquido", "1.234,50")]));
    let _http = serve(&[(2025, &entries)]);
    let run_id = runs::start(None).await?.unwrap();

    app.job(ImportYear { run_id, year: 2025 })
        .await
        .assert_failed_with::<ImportError>();

    assert_eq!(partitions().await, 0);
    app.assert_database_empty("expenses").await;
    app.assert_database_empty("ingestion_run_imports").await;
    app.assert_database_count("imports", 1).await;
    app.assert_database_has(
        "imports",
        json!({
            "status": "rejected",
            "rejected_rule": "value",
            "reason": "row 3001, column vlrLiquido: not an amount",
        }),
    )
    .await;
    // The original is kept even when it is rejected.
    disk.assert_exists(&text("SELECT archive_path FROM imports").await)
        .await;

    Ok(())
}

#[laravel::test]
async fn a_corrupt_file_is_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut damaged = zip(&csv(&rows(2025, 50)));
    let middle = damaged.len() / 3;
    damaged[middle] ^= 0xff;
    let run_id = runs::start(None).await?.unwrap();

    for body in [b"not a zip".to_vec(), damaged] {
        let _http = client::fake().with(&url(2025), client::response().body(body));

        app.job(ImportYear { run_id, year: 2025 })
            .await
            .assert_failed_with::<ImportError>();
    }

    app.assert_database_count("imports", 2).await;
    app.assert_database_missing("imports", json!({ "status": "ready" }))
        .await;
    app.assert_database_has("imports", json!({ "rejected_rule": "unreadable_zip" }))
        .await;

    Ok(())
}

#[test]
fn every_rule_has_a_file_that_breaks_it() {
    let with = |column, value| csv(&[row(&[]), row(&[(column, value)])]);

    for (csv, rule, detail) in [
        (header().replacen("cpf", "outra", 1), Rule::Columns, "32 known ones"),
        (
            csv(&[]).replacen("\"sgUF\";\"sgPartido\"", "\"sgPartido\";\"sgUF\"", 1),
            Rule::Columns,
            "32 known ones",
        ),
        (
            csv(&rows(2025, 1)) + "\"a\";\"b\"\r\n",
            Rule::UnreadableRow,
            "row 2: 2 columns instead of 32",
        ),
        (with("numAno", "2024"), Rule::Period, "row 2, column numAno"),
        (with("numMes", "0"), Rule::Period, "row 2, column numMes"),
        (with("numMes", "13"), Rule::Period, "row 2, column numMes"),
        (with("numMes", ""), Rule::Period, "row 2, column numMes"),
        (with("vlrDocumento", ""), Rule::Value, "vlrDocumento: missing"),
        (with("vlrLiquido", ""), Rule::Value, "vlrLiquido: missing"),
        (with("vlrDocumento", "1e3"), Rule::Value, "vlrDocumento: not an amount"),
        (with("vlrGlosa", "1.005"), Rule::Value, "vlrGlosa: not an amount"),
        (
            with("vlrRestituicao", "x"),
            Rule::Value,
            "vlrRestituicao: not an amount",
        ),
        (with("ideCadastro", "x"), Rule::Value, "ideCadastro: not an integer"),
        (with("numSubCota", ""), Rule::Value, "numSubCota: not an integer"),
        (with("datEmissao", "ontem"), Rule::Value, "datEmissao: not a date"),
        (with("vlrDocumento", "0.0"), Rule::ZeroDocument, "vlrDocumento: zero"),
        (with("txtCNPJCPF", "123"), Rule::SupplierDocument, "txtCNPJCPF"),
        (with("txtCNPJCPF", ""), Rule::SupplierDocument, "txtCNPJCPF"),
        (
            with("txtCNPJCPF", "12.ABC.345/01DE-3A"),
            Rule::SupplierDocument,
            "txtCNPJCPF",
        ),
    ] {
        let (broken, message) = rule_broken_by(&csv);

        assert_eq!(broken, rule, "{message}");
        assert!(message.contains(detail), "{message}");
    }
}

#[test]
fn text_that_is_not_utf8_is_rejected() {
    let mut bytes = csv(&rows(2025, 1)).into_bytes();
    let position = bytes.len() - 10;
    bytes[position] = 0xff;

    let rejection = read_expenses(&zip_of(&[("a.csv", &bytes)]), 2025, |_| true).unwrap_err();

    assert_eq!(rejection.rule, Rule::UnreadableRow);
    assert_eq!(rejection.detail, "row 1: not UTF-8");
}

#[test]
fn the_zip_must_hold_exactly_one_csv_within_the_limit() {
    let content = csv(&rows(2025, 1));
    let one = zip(&content);
    let bytes = content.len() as u64;

    assert_eq!(digest_csv(&one, bytes).unwrap().bytes, bytes);
    assert_eq!(digest_csv(&one, bytes - 1).unwrap_err().rule, Rule::CsvTooLarge);
    for files in [
        &[("readme.txt", content.as_bytes())][..],
        &[("a.csv", content.as_bytes()), ("b.csv", content.as_bytes())],
    ] {
        assert_eq!(digest_csv(&zip_of(files), bytes).unwrap_err().rule, Rule::UnreadableZip);
    }
}

#[test]
fn the_csv_is_hashed_as_published() {
    let digest = digest_csv(&zip_of(&[("a.csv", b"\"ano\";\"valor\"\n\"2025\";\"1.00\"\n")]), 1_000).unwrap();

    assert_eq!(
        digest.sha256,
        "ad1b535dc135d48c1eb7a618743dddd22959d185aa2cad3ac0764944479c8465"
    );
}

#[test]
fn the_file_is_read_in_blocks_and_stops_with_the_database() {
    let zip = zip(&csv(&rows(2025, BLOCK_ROWS * 2 + 1)));
    let mut sizes = Vec::new();

    let read = read_expenses(&zip, 2025, |block| {
        sizes.push(block.len());
        true
    });
    assert_eq!(read.unwrap(), 2001);
    assert_eq!(sizes, [BLOCK_ROWS, BLOCK_ROWS, 1]);

    let mut blocks = 0;
    let _ = read_expenses(&zip, 2025, |_| {
        blocks += 1;
        false
    });
    assert_eq!(blocks, 1);
}

#[laravel::test]
async fn only_failures_that_may_pass_are_transient(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let run_id = runs::start(None).await?.unwrap();

    for (status, transient) in [(403, false), (404, false), (429, true), (500, true), (503, true)] {
        let _http = client::fake().with("*", status);
        let result = app.job(ImportYear { run_id, year: 2025 }).await;
        let error = result.error().unwrap().downcast_ref::<ImportError>().unwrap();

        assert!(matches!(error, ImportError::Status { .. }));
        assert_eq!(error.is_transient(), transient, "{status}");
    }

    let _http = client::fake().with("*", client::failed_connection());
    let result = app.job(ImportYear { run_id, year: 2025 }).await;
    let error = result.error().unwrap().downcast_ref::<ImportError>().unwrap();
    assert!(error.is_transient());

    // Nothing was rejected, because no file was read.
    app.assert_database_empty("imports").await;

    Ok(())
}

#[tokio::test(start_paused = true)]
async fn endless_downloads_time_out() {
    let error = within_limit(2025, std::future::pending::<Result<(), _>>())
        .await
        .unwrap_err();

    assert!(matches!(error, ImportError::TimedOut { year: 2025 }));
    assert!(error.is_transient());
}

#[laravel::test]
async fn oversized_zips_are_refused(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*", client::response().body(vec![0; 50 * 1024 * 1024 + 1]));
    let run_id = runs::start(None).await?.unwrap();

    let result = app.job(ImportYear { run_id, year: 2025 }).await;

    let error = result.error().unwrap().downcast_ref::<ImportError>().unwrap();
    assert!(matches!(error, ImportError::ZipTooLarge { .. }));

    Ok(())
}

/// Runs the real worker, because only it retries.
#[tokio::test]
async fn the_worker_retries_only_transient_failures() {
    let app = sessions::committed_app_with("retries", &[("QUEUE_CONNECTION", "database")]).await;

    app.scope(async || {
        let run_id = runs::start(None).await.unwrap().unwrap();

        for (status, waiting) in [(503, 1), (404, 0)] {
            let http = client::fake().with("*", status);
            db::table("jobs").delete().await.unwrap();
            queue::chain(ImportYear { run_id, year: 2025 }).await.unwrap();
            app.command("queue:work --stop-when-empty").await;

            http.assert_sent_count(1);
            assert_eq!(count("SELECT count(*) FROM jobs").await, waiting, "{status}");
            if waiting == 1 {
                let wait = count(
                    "SELECT round(extract(epoch FROM available_at - (now() AT TIME ZONE 'UTC')))::bigint FROM jobs",
                )
                .await;
                assert!((55..=60).contains(&wait), "the next attempt waits {wait} seconds");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn expenses_can_be_read_while_a_year_loads() {
    let app = sessions::committed_app("reads").await;
    let loading = Arc::new(tokio::sync::Notify::new());
    let loaded = AtomicBool::new(false);

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let run_id = runs::start(None).await.unwrap().unwrap();
        let _http = serve(&[(2024, &rows(2024, 5)), (2025, &rows(2025, BLOCK_ROWS * 10))]);
        app.job(ImportYear { run_id, year: 2024 }).await.assert_succeeded();
        db::listen({
            let loading = Arc::clone(&loading);
            move |query| {
                if query.sql.to_lowercase().starts_with("insert into \"expenses_") {
                    loading.notify_one();
                }
            }
        });

        let load = async {
            app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();
            loaded.store(true, Ordering::SeqCst);
        };
        let read = async {
            loading.notified().await;
            let read = tokio::time::timeout(Duration::from_secs(10), count("SELECT count(*) FROM expenses")).await;

            assert_eq!(read, Ok(5));
            assert!(!loaded.load(Ordering::SeqCst), "the read waited for the load");
        };
        tokio::join!(load, read);

        assert_eq!(count("SELECT count(*) FROM expenses").await, 10_005);
    })
    .await;
}

#[tokio::test]
async fn a_run_that_expires_while_loading_stores_nothing() {
    let app = sessions::committed_app("expired_load").await;
    let loading = Arc::new(tokio::sync::Notify::new());

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let run_id = runs::start(None).await.unwrap().unwrap();
        db::query!("UPDATE ingestion_runs SET started_at = started_at - interval '90 minutes'")
            .update()
            .await
            .unwrap();
        let _http = serve(&[(2025, &rows(2025, BLOCK_ROWS * 10))]);
        db::listen({
            let loading = Arc::clone(&loading);
            move |query| {
                if query.sql.to_lowercase().starts_with("insert into \"expenses_") {
                    loading.notify_one();
                }
            }
        });

        let load = app.job(ImportYear { run_id, year: 2025 });
        let expire = async {
            loading.notified().await;

            runs::start(None).await.unwrap().unwrap()
        };
        let (result, next) = tokio::join!(load, expire);

        result.assert_failed_with::<RunNotActive>();
        assert_ne!(next, run_id);
        assert_eq!(partitions().await, 0);
        assert_eq!(count("SELECT count(*) FROM imports").await, 0);
    })
    .await;
}
