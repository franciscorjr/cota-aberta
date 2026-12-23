//! Compares the published version with the Chamber's own totals.

use std::collections::HashMap;

use cota_core::money::{format_cents, parse_cents};
use laravel::db;
use serde::Deserialize;

use super::snapshots::{PublishedImport, Version, published_imports};

const MONTHLY_TOTALS: &str = include_str!("../../../tests/fixtures/official_monthly_totals.csv");

/// The files collected on 2026-12-23, which every reference total was calculated from.
pub const REFERENCE_FILES: [ReferenceFile; 4] = [
    ReferenceFile {
        year: 2023,
        csv_sha256: "7868cf4092a6e4b630344770f8656eef9f4f8e0395e6ac13febe7f382e628000",
        rows: 232_763,
        used_cents: 24_824_854_409,
    },
    ReferenceFile {
        year: 2024,
        csv_sha256: "28e57c04f594be41895df926b9669bf2428cce3b8fbb96989f1cce5bdf35d6e9",
        rows: 232_945,
        used_cents: 25_404_055_303,
    },
    ReferenceFile {
        year: 2025,
        csv_sha256: "d2cd863d88d83c5f4893325e82fc607bc49cbc0b2630b119b13fb12aee4a7d74",
        rows: 236_744,
        used_cents: 26_519_321_480,
    },
    ReferenceFile {
        year: 2026,
        csv_sha256: "a13bccaf6a25a152cfdad0315166cca20db9404c63a38c05ff7cadbdfcc47035",
        rows: 184_525,
        used_cents: 23_226_227_176,
    },
];

/// Every deputy's entries from February 2023 to August 2026.
const REFERENCE_PERIOD: PeriodTotals = PeriodTotals {
    used_cents: 92_035_029_626,
    deputies: 657,
    entries: 837_158,
};

pub struct ReferenceFile {
    pub year: i32,
    pub csv_sha256: &'static str,
    pub rows: i32,
    pub used_cents: i64,
}

#[derive(Debug, PartialEq, db::FromRow)]
pub struct PeriodTotals {
    pub used_cents: i64,
    pub deputies: i64,
    pub entries: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonthStatus {
    /// The page of the Chamber shows the calculated total.
    Match,
    /// The page of the Chamber differs for a known reason, so the calculated total is expected.
    KnownDifference,
}

pub struct OfficialMonth {
    pub deputy_id: i32,
    pub year: i32,
    pub month: i32,
    pub status: MonthStatus,
    pub expected_cents: i64,
}

#[derive(Deserialize)]
struct OfficialRow {
    deputy_id: i32,
    year: i32,
    month: i32,
    official_total: String,
    calculated_total: String,
    status: MonthStatus,
}

/// What the published version holds, in the terms of the official totals.
pub struct Published {
    pub imports: Vec<PublishedImport>,
    /// Used cents by deputy, year and month.
    pub months: HashMap<(i32, i32, i32), i64>,
    pub period: PeriodTotals,
}

#[derive(Debug, PartialEq)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    /// The file is not the one the reference came from, so a difference isn't an error.
    pub source_changed: bool,
    pub detail: String,
}

impl Check {
    pub fn failed(&self) -> bool {
        !self.passed && !self.source_changed
    }
}

pub fn official_months() -> laravel::Result<Vec<OfficialMonth>> {
    csv::Reader::from_reader(MONTHLY_TOTALS.as_bytes())
        .deserialize()
        .map(|row| {
            let row: OfficialRow = row?;
            let total = match row.status {
                MonthStatus::Match => &row.official_total,
                MonthStatus::KnownDifference => &row.calculated_total,
            };

            Ok(OfficialMonth {
                deputy_id: row.deputy_id,
                year: row.year,
                month: row.month,
                status: row.status,
                expected_cents: parse_cents(total)?
                    .ok_or_else(|| laravel::Error::msg("an official month has no total"))?,
            })
        })
        .collect()
}

pub async fn published(version: &Version) -> laravel::Result<Published> {
    #[derive(db::FromRow)]
    struct MonthTotal {
        deputy_id: i32,
        year: i32,
        month: i32,
        used_cents: i64,
    }

    let snapshot_id = version.id;
    let months: Vec<MonthTotal> = db::query!(
        "SELECT deputy_id, year::integer AS year, month::integer AS month, sum(used_cents)::bigint AS used_cents
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id IS NOT NULL
         GROUP BY deputy_id, year, month"
    )
    .select_as()
    .await?;
    let period = db::query!(
        "SELECT coalesce(sum(used_cents), 0)::bigint AS used_cents, count(DISTINCT deputy_id) AS deputies,
                count(*) AS entries
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id IS NOT NULL
           AND (year, month) BETWEEN (2023, 2) AND (2026, 8)"
    )
    .select_one_as()
    .await?
    .ok_or_else(|| laravel::Error::msg("the totals query returned no row"))?;

    Ok(Published {
        imports: published_imports(snapshot_id).await?,
        months: months
            .into_iter()
            .map(|total| ((total.deputy_id, total.year, total.month), total.used_cents))
            .collect(),
        period,
    })
}

pub fn compare(official: &[OfficialMonth], published: &Published) -> Vec<Check> {
    let mut checks = Vec::new();
    for (status, name) in [
        (MonthStatus::Match, "months equal to the official total"),
        (
            MonthStatus::KnownDifference,
            "months with a known difference equal to the calculated total",
        ),
    ] {
        checks.extend(compare_months(official, published, status, name));
    }
    for reference in &REFERENCE_FILES {
        checks.push(compare_file(reference, published));
    }
    checks.push(Check {
        name: "deputies from Feb/2023 to Aug/2026".into(),
        passed: published.period == REFERENCE_PERIOD,
        source_changed: REFERENCE_FILES
            .iter()
            .any(|reference| !is_reference(reference.year, published)),
        detail: difference(&describe_period(&REFERENCE_PERIOD), &describe_period(&published.period)),
    });

    checks
}

/// One line with the count, and one more for each month that differs.
fn compare_months(official: &[OfficialMonth], published: &Published, status: MonthStatus, name: &str) -> Vec<Check> {
    let months: Vec<_> = official.iter().filter(|month| month.status == status).collect();
    let differences: Vec<Check> = months
        .iter()
        .filter_map(|month| {
            let key = (month.deputy_id, month.year, month.month);
            let found = published.months.get(&key).copied();
            (found != Some(month.expected_cents)).then(|| Check {
                name: format!("deputy {}, {:02}/{}", month.deputy_id, month.month, month.year),
                passed: false,
                source_changed: !is_reference(month.year, published),
                detail: difference(
                    &format_cents(month.expected_cents),
                    &found.map_or("nothing".into(), format_cents),
                ),
            })
        })
        .collect();

    let mut checks = vec![Check {
        name: name.into(),
        passed: differences.is_empty(),
        source_changed: !differences.iter().any(Check::failed),
        detail: format!("{} of {}", months.len() - differences.len(), months.len()),
    }];
    checks.extend(differences);

    checks
}

fn compare_file(reference: &ReferenceFile, published: &Published) -> Check {
    let describe = |rows: i32, cents: i64| format!("{rows} rows, R$ {}", format_cents(cents));
    let expected = describe(reference.rows, reference.used_cents);
    let found = published
        .imports
        .iter()
        .find(|import| import.year == reference.year)
        .map_or("nothing".into(), |import| describe(import.rows, import.used_cents));

    Check {
        name: format!("file of {}", reference.year),
        passed: found == expected,
        source_changed: !is_reference(reference.year, published),
        detail: difference(&expected, &found),
    }
}

fn is_reference(year: i32, published: &Published) -> bool {
    let Some(import) = published.imports.iter().find(|import| import.year == year) else {
        return false;
    };

    REFERENCE_FILES
        .iter()
        .any(|reference| reference.year == year && reference.csv_sha256 == import.csv_sha256)
}

fn describe_period(totals: &PeriodTotals) -> String {
    format!(
        "R$ {}, {} deputies, {} entries",
        format_cents(totals.used_cents),
        totals.deputies,
        totals.entries
    )
}

fn difference(expected: &str, found: &str) -> String {
    if expected == found {
        found.into()
    } else {
        format!("expected {expected}, found {found}")
    }
}
