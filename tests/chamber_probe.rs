use std::io::{Cursor, Write};

use app::jobs::probe_chamber_file::{ProbeChamberFile, ProbeError, digest_csv, within_limit};
use laravel::http::client;
use laravel::queue;
use laravel::testing::prelude::*;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const CSV: &[u8] = b"\"ano\";\"valor\"\n\"2025\";\"1.00\"\n";
const CSV_SHA256: &str = "ad1b535dc135d48c1eb7a618743dddd22959d185aa2cad3ac0764944479c8465";

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[laravel::test]
async fn the_command_only_queues_the_download(app: Application) {
    let http = client::fake();
    let jobs = queue::fake();

    app.command("chamber:probe 2025").await.assert_successful();

    jobs.assert_pushed_where::<ProbeChamberFile>(|pushed| pushed.job().year == 2025);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn years_outside_the_range_are_refused(app: Application) {
    let jobs = queue::fake();

    app.command("chamber:probe 2022").await.assert_failed();
    app.command("chamber:probe 2028").await.assert_failed();

    jobs.assert_nothing_pushed();
}

#[laravel::test]
async fn the_official_file_is_downloaded(app: Application) {
    let zip = zip_of(&[("Ano-2025.csv", CSV)]);
    let http = client::fake().with(
        "https://www.camara.leg.br/cotas/Ano-2025.csv.zip",
        client::response().header("Content-Type", "application/zip").body(zip),
    );

    app.job(ProbeChamberFile { year: 2025 }).await.assert_succeeded();

    http.assert_sent_count(1);
}

#[laravel::test]
async fn refused_downloads_fail(app: Application) {
    for status in [403, 404] {
        let _http = client::fake().with("*", status);

        app.job(ProbeChamberFile { year: 2025 })
            .await
            .assert_failed_with::<ProbeError>();
    }
}

#[laravel::test]
async fn lost_connections_fail(app: Application) {
    let _http = client::fake().with("*", client::failed_connection());

    app.job(ProbeChamberFile { year: 2025 }).await.assert_failed();
}

#[tokio::test(start_paused = true)]
async fn endless_downloads_time_out() {
    let error = within_limit(std::future::pending::<laravel::Result<()>>())
        .await
        .unwrap_err();

    assert!(error.is::<ProbeError>());
    assert!(error.to_string().contains("80 seconds"));
}

#[laravel::test]
async fn oversized_zips_are_refused(app: Application) {
    let _http = client::fake().with("*", client::response().body(vec![0; 50 * 1024 * 1024 + 1]));

    app.job(ProbeChamberFile { year: 2025 })
        .await
        .assert_failed_with::<ProbeError>();
}

#[test]
fn the_csv_is_hashed_as_published() {
    let digest = digest_csv(&zip_of(&[("Ano-2025.csv", CSV)]), 1_000).unwrap();

    assert_eq!(digest.bytes, CSV.len() as u64);
    assert_eq!(digest.sha256, CSV_SHA256);
}

#[test]
fn oversized_csvs_are_refused() {
    let zip = zip_of(&[("Ano-2025.csv", CSV)]);

    assert!(digest_csv(&zip, CSV.len() as u64).is_ok());
    assert!(matches!(
        digest_csv(&zip, CSV.len() as u64 - 1),
        Err(ProbeError::CsvTooLarge(_))
    ));
}

#[test]
fn zips_must_hold_exactly_one_csv() {
    let none = zip_of(&[("readme.txt", CSV)]);
    let two = zip_of(&[("a.csv", CSV), ("b.csv", CSV)]);

    assert!(matches!(digest_csv(&none, 1_000), Err(ProbeError::CsvCount(0))));
    assert!(matches!(digest_csv(&two, 1_000), Err(ProbeError::CsvCount(2))));
    assert!(matches!(
        digest_csv(b"not a zip", 1_000),
        Err(ProbeError::InvalidZip(_))
    ));
}
