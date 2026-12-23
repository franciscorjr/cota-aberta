#[path = "support/chamber.rs"]
mod chamber;

use std::collections::HashMap;

use app::services::ingestion::official::{
    MonthStatus, PeriodTotals, Published, REFERENCE_FILES, compare, official_months,
};
use app::services::ingestion::snapshots::PublishedImport;
use chamber::{rows, serve};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

/// A version that agrees with every reference.
fn reference_version() -> Published {
    Published {
        imports: REFERENCE_FILES
            .iter()
            .map(|file| PublishedImport {
                year: file.year,
                import_id: 1,
                csv_sha256: file.csv_sha256.into(),
                rows: file.rows,
                used_cents: file.used_cents,
                collected_at: Timestamp::UNIX_EPOCH,
            })
            .collect(),
        months: official_months()
            .unwrap()
            .iter()
            .map(|month| ((month.deputy_id, month.year, month.month), month.expected_cents))
            .collect::<HashMap<_, _>>(),
        period: PeriodTotals {
            used_cents: 92_035_029_626,
            deputies: 657,
            entries: 837_158,
        },
    }
}

fn failures(published: &Published) -> Vec<String> {
    compare(&official_months().unwrap(), published)
        .into_iter()
        .filter(|check| check.failed())
        .map(|check| check.name)
        .collect()
}

#[test]
fn the_official_months_are_embedded() {
    let months = official_months().unwrap();
    let count = |status| months.iter().filter(|month| month.status == status).count();

    assert_eq!(count(MonthStatus::Match), 246);
    assert_eq!(count(MonthStatus::KnownDifference), 3);
}

#[test]
fn a_version_equal_to_the_references_passes() {
    let checks = compare(&official_months().unwrap(), &reference_version());

    assert_eq!(checks.len(), 7);
    assert!(checks.iter().all(|check| check.passed));
    assert_eq!(checks[0].detail, "246 of 246");
    assert_eq!(checks[1].detail, "3 of 3");
}

#[test]
fn a_difference_of_one_cent_in_a_reference_file_fails() {
    let first = &official_months().unwrap()[0];
    let mut published = reference_version();
    *published
        .months
        .get_mut(&(first.deputy_id, first.year, first.month))
        .unwrap() += 1;
    assert_eq!(failures(&published).len(), 2);

    let mut published = reference_version();
    published.imports[1].used_cents += 1;
    assert_eq!(failures(&published), ["file of 2024"]);

    let mut published = reference_version();
    published.period.entries -= 1;
    assert_eq!(failures(&published), ["deputies from Feb/2023 to Aug/2026"]);
}

#[test]
fn a_difference_in_a_new_file_means_the_source_changed() {
    let mut published = reference_version();
    published.imports[3].csv_sha256 = "0".repeat(64);
    published.imports[3].rows += 10;
    published.period.entries += 10;
    for ((_, year, _), cents) in &mut published.months {
        *cents += i64::from(*year == 2026);
    }

    assert!(failures(&published).is_empty());

    // The other files are still the reference ones.
    published.months.retain(|(_, year, _), _| *year != 2025);
    assert!(!failures(&published).is_empty());
}

#[laravel::test]
async fn verifying_needs_a_version(app: Application) {
    app.command("expenses:verify").await.assert_exit_code(1);
}

#[laravel::test]
async fn other_files_are_reported_as_a_change_in_the_source(app: Application) -> laravel::Result<()> {
    app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2023, &rows(2023, 3))]);
    app.command("expenses:import").await.assert_successful();

    app.command("expenses:verify")
        .await
        .assert_successful()
        .assert_output_contains("[SOURCE CHANGED] months equal to the official total: 0 of 246")
        .assert_output_contains("[SOURCE CHANGED] file of 2023: expected 232763 rows, R$ 248248544.09, found 3 rows");

    Ok(())
}
