//! Compares the published calculation with the limits the Chamber publishes, and with the same
//! calculation done outside this project.

use std::collections::{BTreeSet, HashMap};

use cota_core::money::format_cents;
use cota_core::period::Date;
use cota_core::ranking::PeriodUse;
use laravel::db;
use serde::Deserialize;

use super::periods;
use super::registry::content::date;
use super::registry::validation::{seats_held, stored_exercises};

const LIMITS: &str = include_str!("../../tests/fixtures/official_quota_limits.csv");
const CALCULATION: &str = include_str!("../../tests/fixtures/reference_quota.csv");

/// The year of 2026 wasn't over when the limits were collected, so the ones that reach its last
/// month may still change.
const UNFINISHED: (i32, u8) = (2026, 12);

/// The periods of the reference calculation, all until August 2026.
pub const PERIODS: [Period; 5] = [
    Period::new("2023", (2023, 2), (2023, 12), 566, 530),
    Period::new("2024", (2024, 1), (2024, 12), 580, 558),
    Period::new("2025", (2025, 1), (2025, 12), 578, 528),
    Period::new("2026", (2026, 1), (2026, 8), 568, 542),
    Period::new("57", (2023, 2), (2026, 8), 647, 631),
];

pub struct Period {
    pub name: &'static str,
    pub first: (i32, u8),
    pub last: (i32, u8),
    pub deputies: usize,
    pub ranked: usize,
}

impl Period {
    const fn new(name: &'static str, first: (i32, u8), last: (i32, u8), deputies: usize, ranked: usize) -> Self {
        Self {
            name,
            first,
            last,
            deputies,
            ranked,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitStatus {
    /// The limit is the base quota.
    Match,
    /// The limit is higher, which additional quotas of some positions explain.
    OfficialAbove,
    /// The Chamber gave the day the seat changed hands to the other deputy.
    HandoverDay,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OfficialLimit {
    pub deputy_id: i32,
    pub year: i32,
    pub last_month: u8,
    pub official_limit_cents: i64,
    pub base_quota_cents: i64,
    pub status: LimitStatus,
}

impl OfficialLimit {
    fn accepts(&self, base_quota_cents: i64) -> bool {
        let expected = base_quota_cents == self.base_quota_cents;

        match self.status {
            LimitStatus::Match => expected && base_quota_cents == self.official_limit_cents,
            LimitStatus::OfficialAbove => expected && base_quota_cents < self.official_limit_cents,
            LimitStatus::HandoverDay => expected,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ReferenceRow {
    pub deputy_id: i32,
    pub period: String,
    pub exercise_days: i64,
    pub base_quota_cents: i64,
    pub used_cents: i64,
}

/// What the published version holds, in the terms of the references.
pub struct Published {
    /// Base quota by deputy, year and month.
    pub quotas: HashMap<(i32, i32, u8), i64>,
    /// In the order of [`PERIODS`].
    pub periods: Vec<Vec<PeriodUse>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    /// Differs from a limit that may still change.
    Warning,
    /// Differs from the reference calculation, because the Chamber may correct its data.
    Different,
    Failed,
}

#[derive(Debug, PartialEq)]
pub struct Check {
    pub outcome: Outcome,
    pub text: String,
}

pub fn official_limits() -> laravel::Result<Vec<OfficialLimit>> {
    Ok(csv::Reader::from_reader(LIMITS.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

pub fn reference_rows() -> laravel::Result<Vec<ReferenceRow>> {
    Ok(csv::Reader::from_reader(CALCULATION.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

pub async fn published(snapshot_id: i64) -> laravel::Result<Published> {
    let quotas: Vec<(i32, i16, i16, i64)> = db::query!(
        "SELECT deputy_id, year, month, base_quota_cents FROM deputy_months WHERE snapshot_id = {snapshot_id}"
    )
    .select_as()
    .await?;
    let mut uses = Vec::new();
    for period in &PERIODS {
        uses.push(periods::uses(snapshot_id, period.first, period.last).await?);
    }

    Ok(Published {
        quotas: quotas
            .into_iter()
            .map(|(deputy_id, year, month, cents)| ((deputy_id, i32::from(year), month as u8), cents))
            .collect(),
        periods: uses,
    })
}

/// The days with the fewest and the most deputies in office, until the version was published.
pub async fn seats_range(
    registry_import_id: i64,
    published_on: laravel::time::civil::Date,
) -> laravel::Result<Option<[(Date, usize); 2]>> {
    let exercises = stored_exercises(registry_import_id).await?;
    let days: Vec<_> = seats_held(&exercises, date(published_on)).collect();
    let fewest = days.iter().min_by_key(|(_, seats)| *seats);
    let most = days.iter().max_by_key(|(_, seats)| *seats);

    Ok(fewest.zip(most).map(|(fewest, most)| [*fewest, *most]))
}

pub fn compare(limits: &[OfficialLimit], rows: &[ReferenceRow], published: &Published) -> Vec<Check> {
    let mut checks = Vec::new();
    for (status, name) in [
        (LimitStatus::Match, "limits equal to the base quota"),
        (LimitStatus::OfficialAbove, "limits above the base quota"),
        (LimitStatus::HandoverDay, "limits that differ by a handover day"),
    ] {
        checks.extend(compare_limits(limits, published, status, name));
    }
    checks.extend(compare_calculation(rows, published));
    checks.extend(
        PERIODS
            .iter()
            .zip(&published.periods)
            .map(|(period, uses)| count(period, uses)),
    );

    checks
}

/// One line with the count, and one more for each limit that differs.
fn compare_limits(limits: &[OfficialLimit], published: &Published, status: LimitStatus, name: &str) -> Vec<Check> {
    let limits: Vec<_> = limits.iter().filter(|limit| limit.status == status).collect();
    let differences: Vec<Check> = limits
        .iter()
        .filter_map(|limit| {
            let base_quota_cents = (1..=limit.last_month)
                .filter_map(|month| published.quotas.get(&(limit.deputy_id, limit.year, month)))
                .sum();
            let outcome = if (limit.year, limit.last_month) == UNFINISHED {
                Outcome::Warning
            } else {
                Outcome::Failed
            };

            (!limit.accepts(base_quota_cents)).then(|| Check {
                outcome,
                text: format!(
                    "deputy {}, {} until month {}: expected R$ {}, found R$ {}",
                    limit.deputy_id,
                    limit.year,
                    limit.last_month,
                    format_cents(limit.base_quota_cents),
                    format_cents(base_quota_cents)
                ),
            })
        })
        .collect();
    let outcome = match differences.iter().map(|check| check.outcome) {
        mut outcomes if outcomes.clone().any(|outcome| outcome == Outcome::Failed) => {
            outcomes.find(|outcome| *outcome == Outcome::Failed)
        }
        mut outcomes => outcomes.next(),
    };

    let mut checks = vec![Check {
        outcome: outcome.unwrap_or(Outcome::Passed),
        text: format!("{name}: {} of {}", limits.len() - differences.len(), limits.len()),
    }];
    checks.extend(differences);

    checks
}

fn compare_calculation(rows: &[ReferenceRow], published: &Published) -> Vec<Check> {
    let mut differences = Vec::new();
    for (period, uses) in PERIODS.iter().zip(&published.periods) {
        let found: HashMap<i32, &PeriodUse> = uses.iter().map(|person| (person.deputy_id, person)).collect();
        let mut expected = BTreeSet::new();
        for row in rows.iter().filter(|row| row.period == period.name) {
            expected.insert(row.deputy_id);
            let found = found.get(&row.deputy_id).map_or((0, 0, 0), |person| {
                (person.exercise_days, person.base_quota_cents, person.used_cents)
            });
            let expected = (row.exercise_days, row.base_quota_cents, row.used_cents);
            if found != expected {
                differences.push(format!(
                    "deputy {}, {}: expected {}, found {}",
                    row.deputy_id,
                    period.name,
                    describe(expected),
                    describe(found)
                ));
            }
        }
        for person in uses
            .iter()
            .filter(|person| person.is_deputy() && !expected.contains(&person.deputy_id))
        {
            differences.push(format!(
                "deputy {}, {}: not in the reference",
                person.deputy_id, period.name
            ));
        }
    }

    let mut checks = vec![Check {
        outcome: if differences.is_empty() {
            Outcome::Passed
        } else {
            Outcome::Different
        },
        text: format!(
            "reference calculation: {} rows, {} differences",
            rows.len(),
            differences.len()
        ),
    }];
    checks.extend(differences.into_iter().map(|text| Check {
        outcome: Outcome::Different,
        text,
    }));

    checks
}

fn describe((days, base_quota_cents, used_cents): (i64, i64, i64)) -> String {
    format!(
        "{days} days, quota R$ {}, used R$ {}",
        format_cents(base_quota_cents),
        format_cents(used_cents)
    )
}

/// How many people were deputies in the period, and how many of them are ranked.
fn count(period: &Period, uses: &[PeriodUse]) -> Check {
    let deputies: Vec<_> = uses.iter().filter(|person| person.is_deputy()).collect();
    let ranked = deputies.iter().filter(|person| person.is_eligible()).count();
    let used_cents = deputies.iter().map(|person| person.used_cents).sum();
    let mut text = format!(
        "{}: {} in office, {ranked} ranked, R$ {} used",
        period.name,
        deputies.len(),
        format_cents(used_cents)
    );
    let passed = deputies.len() == period.deputies && ranked == period.ranked;
    if !passed {
        text += &format!(" (expected {} and {})", period.deputies, period.ranked);
    }

    Check {
        outcome: if passed { Outcome::Passed } else { Outcome::Different },
        text,
    }
}
