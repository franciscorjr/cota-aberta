//! Compares the published calculation with the limits the Chamber publishes, and with the same
//! calculation done outside this project.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use cota_core::category::Category;
use cota_core::money::format_cents;
use cota_core::period::Date;
use cota_core::ranking::{Direction, MIN_EXERCISE_DAYS, Measure, PeriodUse, rank};
use laravel::db;
use serde::Deserialize;

use super::ingestion::snapshots::Version;
use super::periods;
use super::registry::content::date;
use super::registry::validation::{seats_held, stored_exercises};
use super::site;
use super::site::filters::{EXPENSE_FILTERS, read_range};
use super::suppliers::{self, Received};

const LIMITS: &str = include_str!("../../tests/fixtures/official_quota_limits.csv");
const CALCULATION: &str = include_str!("../../tests/fixtures/reference_quota.csv");
const RANKING: &str = include_str!("../../tests/fixtures/reference_ranking.csv");
const CATEGORIES: &str = include_str!("../../tests/fixtures/reference_categories.csv");
const RANGES: &str = include_str!("../../tests/fixtures/reference_ranges.csv");
const SUPPLIERS: &str = include_str!("../../tests/fixtures/reference_suppliers.csv");

/// How many companies received in each of the [`PERIODS`], and how much.
const COMPANIES: [(usize, i64); 5] = [
    (20_434, 22_310_988_760),
    (22_165, 24_341_720_085),
    (22_003, 25_433_174_043),
    (20_141, 16_518_405_936),
    (44_476, 88_604_288_824),
];

/// The year of 2026 wasn't over when the limits were collected, so the ones that reach its last
/// month may still change.
const UNFINISHED: (i32, u8) = (2026, 12);

/// The periods of the reference calculation, all until August 2026.
pub const PERIODS: [Period; 5] = [
    Period::new("2023", (2023, 2), (2023, 12), 566, 530, 23_161_906_784),
    Period::new("2024", (2024, 1), (2024, 12), 580, 558, 25_302_249_140),
    Period::new("2025", (2025, 1), (2025, 12), 578, 528, 26_405_469_432),
    Period::new("2026", (2026, 1), (2026, 8), 568, 542, 17_167_409_013),
    Period::new("57", (2023, 2), (2026, 8), 647, 631, 92_037_034_369),
];

pub struct Period {
    pub name: &'static str,
    pub first: (i32, u8),
    pub last: (i32, u8),
    pub deputies: usize,
    pub ranked: usize,
    /// Of every deputy of the legislature, so that the years add up to it.
    pub used_cents: i64,
}

impl Period {
    const fn new(
        name: &'static str,
        first: (i32, u8),
        last: (i32, u8),
        deputies: usize,
        ranked: usize,
        used_cents: i64,
    ) -> Self {
        Self {
            name,
            first,
            last,
            deputies,
            ranked,
            used_cents,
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

/// The positions of a deputy in a period, and the monthly average.
#[derive(Clone, Debug, Deserialize)]
pub struct RankingRow {
    pub period: String,
    pub deputy_id: i32,
    pub highest_share: usize,
    pub lowest_share: usize,
    pub highest_total: usize,
    pub highest_average: usize,
    pub monthly_average_cents: i64,
}

/// The total of a category in a period, of the legislature's deputies.
#[derive(Clone, Debug, Deserialize)]
pub struct CategoryRow {
    pub period: String,
    pub category: String,
    pub used_cents: i64,
}

/// What one of the 100 companies that received the most in a period received.
#[derive(Clone, Debug, Deserialize)]
pub struct SupplierRow {
    pub period: String,
    pub cnpj: String,
    pub used_cents: i64,
    pub deputy_count: i64,
    pub entry_count: i64,
}

/// The positions of a deputy in a range of months, by the total and by the monthly average.
#[derive(Clone, Debug, Deserialize)]
pub struct RangeRow {
    /// Such as `2025-03`.
    pub first_month: String,
    pub last_month: String,
    /// The code of the ranking's filter, or nothing for every expense.
    pub expense: Option<String>,
    pub deputy_id: i32,
    pub exercise_days: i64,
    pub used_cents: i64,
    pub highest_total: usize,
    pub lowest_total: usize,
    pub highest_average: usize,
    pub monthly_average_cents: i64,
}

impl RangeRow {
    fn range(&self) -> RangeKey {
        (self.first_month.clone(), self.last_month.clone(), self.expense.clone())
    }
}

/// The first and the last month, and the kind of expense.
pub type RangeKey = (String, String, Option<String>);

/// What the pages compare in a range.
#[derive(Clone, Debug, Default)]
pub struct PublishedRange {
    pub uses: Vec<PeriodUse>,
    pub min_days: i64,
}

/// What the published version holds, in the terms of the references.
pub struct Published {
    /// Base quota by deputy, year and month.
    pub quotas: HashMap<(i32, i32, u8), i64>,
    /// In the order of [`PERIODS`], which ends with the whole legislature.
    pub periods: Vec<Vec<PeriodUse>>,
    /// The use by person and category, in the order of [`PERIODS`].
    pub categories: Vec<Vec<(i32, String, i64)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    /// Differs from a limit that may still change.
    Warning,
    /// Differs from the reference calculation, because the Chamber may correct its data.
    Different,
    /// Differs from the reference of a range, whose settled months only change when the Chamber
    /// corrects them.
    SourceChanged,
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

pub fn ranking_rows() -> laravel::Result<Vec<RankingRow>> {
    Ok(csv::Reader::from_reader(RANKING.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

pub fn category_rows() -> laravel::Result<Vec<CategoryRow>> {
    Ok(csv::Reader::from_reader(CATEGORIES.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

pub fn range_rows() -> laravel::Result<Vec<RangeRow>> {
    Ok(csv::Reader::from_reader(RANGES.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

/// The ranges of these rows, read as the ranking's page reads them.
pub async fn published_ranges(
    version: &site::version::Version,
    rows: &[RangeRow],
) -> laravel::Result<BTreeMap<RangeKey, PublishedRange>> {
    let timeline = version.timeline();
    let mut ranges = BTreeMap::new();
    for key in rows.iter().map(RangeRow::range).collect::<BTreeSet<_>>() {
        let (first, last, expense) = &key;
        let Some(range) = read_range(Some(first), Some(last), &timeline) else {
            continue;
        };
        let categories = EXPENSE_FILTERS
            .into_iter()
            .find(|filter| Some(filter.code) == expense.as_deref())
            .map(|filter| filter.categories);
        let people = site::people::in_office(version, range).await?;
        ranges.insert(
            key,
            PublishedRange {
                uses: people.iter().map(|person| person.period_use(categories)).collect(),
                min_days: timeline.min_exercise_days(range),
            },
        );
    }

    Ok(ranges)
}

pub fn supplier_rows() -> laravel::Result<Vec<SupplierRow>> {
    Ok(csv::Reader::from_reader(SUPPLIERS.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()?)
}

/// What each company received in the published version, in the order of [`PERIODS`].
pub async fn published_suppliers(version: &Version) -> laravel::Result<Vec<Vec<Received>>> {
    let mut suppliers = Vec::new();
    for period in &PERIODS {
        suppliers.push(suppliers::received(version, (period.first.0, period.last.0), period.last).await?);
    }

    Ok(suppliers)
}

pub async fn published(snapshot_id: i64) -> laravel::Result<Published> {
    let quotas: Vec<(i32, i16, i16, i64)> = db::query!(
        "SELECT deputy_id, year, month, base_quota_cents FROM deputy_months WHERE snapshot_id = {snapshot_id}"
    )
    .select_as()
    .await?;
    let (mut uses, mut categories) = (Vec::new(), Vec::new());
    for period in &PERIODS {
        uses.push(periods::uses(snapshot_id, period.first, period.last).await?);
        categories.push(periods::categories(snapshot_id, period.first, period.last).await?);
    }

    Ok(Published {
        quotas: quotas
            .into_iter()
            .map(|(deputy_id, year, month, cents)| ((deputy_id, i32::from(year), month as u8), cents))
            .collect(),
        periods: uses,
        categories,
    })
}

/// The days with the fewest and the most deputies in office, until the version was published.
pub async fn seats_range(
    registry_import_id: i64,
    until: laravel::time::civil::Date,
) -> laravel::Result<Option<[(Date, usize); 2]>> {
    let exercises = stored_exercises(registry_import_id).await?;
    let days: Vec<_> = seats_held(&exercises, date(until)).collect();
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
    let deputies = published
        .periods
        .last()
        .map(|uses| periods::deputies(uses))
        .unwrap_or_default();
    checks.extend(
        PERIODS
            .iter()
            .zip(&published.periods)
            .map(|(period, uses)| summarize(period, uses, &deputies)),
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

    with_differences("reference calculation", rows.len(), differences)
}

/// Compares the positions and the averages, which come from the same rules the pages use.
pub fn compare_ranking(rows: &[RankingRow], published: &Published) -> Vec<Check> {
    const RANKINGS: [(Measure, Direction); 4] = [
        (Measure::QuotaShare, Direction::HighestUse),
        (Measure::QuotaShare, Direction::LowestUse),
        (Measure::TotalUsed, Direction::HighestUse),
        (Measure::MonthlyAverage, Direction::HighestUse),
    ];

    let mut differences = Vec::new();
    for (period, uses) in PERIODS.iter().zip(&published.periods) {
        let mut found: BTreeMap<i32, ([usize; 4], i64)> = BTreeMap::new();
        for (index, (measure, direction)) in RANKINGS.into_iter().enumerate() {
            for position in rank(uses, measure, direction, MIN_EXERCISE_DAYS) {
                found.entry(position.deputy_id).or_default().0[index] = position.position;
            }
        }
        for person in uses.iter().filter(|person| person.is_eligible(MIN_EXERCISE_DAYS)) {
            found.entry(person.deputy_id).or_default().1 = person.monthly_average_cents().unwrap_or_default();
        }

        for row in rows.iter().filter(|row| row.period == period.name) {
            let positions = [
                row.highest_share,
                row.lowest_share,
                row.highest_total,
                row.highest_average,
            ];
            let expected = (positions, row.monthly_average_cents);
            let found = found.remove(&row.deputy_id);
            if found != Some(expected) {
                differences.push(format!(
                    "deputy {}, {}: expected {}, found {}",
                    row.deputy_id,
                    period.name,
                    describe_position(expected),
                    found.map_or("no position".into(), describe_position)
                ));
            }
        }
        differences.extend(
            found
                .into_keys()
                .map(|deputy_id| format!("deputy {deputy_id}, {}: not in the reference ranking", period.name)),
        );
    }

    with_differences("reference ranking", rows.len(), differences)
}

/// Compares the days, the totals, the averages and the positions of each range.
pub fn compare_ranges(rows: &[RangeRow], published: &BTreeMap<RangeKey, PublishedRange>) -> Vec<Check> {
    const RANKINGS: [(Measure, Direction); 3] = [
        (Measure::TotalUsed, Direction::HighestUse),
        (Measure::TotalUsed, Direction::LowestUse),
        (Measure::MonthlyAverage, Direction::HighestUse),
    ];

    let mut expected: BTreeMap<RangeKey, Vec<&RangeRow>> = BTreeMap::new();
    for row in rows {
        expected.entry(row.range()).or_default().push(row);
    }
    let mut differences = Vec::new();
    for (key, rows) in expected {
        let PublishedRange { uses, min_days } = published.get(&key).cloned().unwrap_or_default();
        let (first, last, expense) = &key;
        let name = format!("{first} to {last}, {}", expense.as_deref().unwrap_or("every expense"));
        let mut positions: HashMap<i32, [usize; 3]> = HashMap::new();
        for (index, (measure, direction)) in RANKINGS.into_iter().enumerate() {
            for position in rank(&uses, measure, direction, min_days) {
                positions.entry(position.deputy_id).or_default()[index] = position.position;
            }
        }
        let mut found: BTreeMap<i32, _> = uses
            .iter()
            .filter(|person| person.is_eligible(min_days))
            .map(|person| {
                let positions = positions.get(&person.deputy_id).copied().unwrap_or_default();
                let average = person.monthly_average_cents().unwrap_or_default();

                (
                    person.deputy_id,
                    (person.exercise_days, person.used_cents, positions, average),
                )
            })
            .collect();

        for row in rows {
            let positions = [row.highest_total, row.lowest_total, row.highest_average];
            let expected = (row.exercise_days, row.used_cents, positions, row.monthly_average_cents);
            let found = found.remove(&row.deputy_id);
            if found != Some(expected) {
                differences.push(format!(
                    "deputy {}, {name}: expected {}, found {}",
                    row.deputy_id,
                    describe_range(expected),
                    found.map_or("no position".into(), describe_range)
                ));
            }
        }
        differences.extend(
            found
                .into_keys()
                .map(|deputy_id| format!("deputy {deputy_id}, {name}: not in the reference")),
        );
    }

    let mut checks = with_differences("reference ranges", rows.len(), differences);
    for check in &mut checks {
        if check.outcome == Outcome::Different {
            check.outcome = Outcome::SourceChanged;
        }
    }

    checks
}

fn describe_range((days, used_cents, positions, average): (i64, i64, [usize; 3], i64)) -> String {
    let [highest, lowest, by_average] = positions;

    format!(
        "{days} days, used R$ {}, positions {highest}, {lowest} and {by_average}, average R$ {}",
        format_cents(used_cents),
        format_cents(average)
    )
}

fn describe_position((positions, average): ([usize; 4], i64)) -> String {
    let [highest, lowest, total, by_average] = positions;

    format!(
        "positions {highest}, {lowest}, {total} and {by_average}, average R$ {}",
        format_cents(average)
    )
}

/// Compares the total of each category, and checks that they add up to the total of the period.
pub fn compare_categories(rows: &[CategoryRow], published: &Published) -> Vec<Check> {
    let deputies = published
        .periods
        .last()
        .map(|uses| periods::deputies(uses))
        .unwrap_or_default();
    let mut differences = Vec::new();
    for ((period, uses), categories) in PERIODS.iter().zip(&published.periods).zip(&published.categories) {
        let total = |category: &str| -> i64 {
            categories
                .iter()
                .filter(|(deputy_id, code, _)| code == category && deputies.contains(deputy_id))
                .map(|(.., used_cents)| used_cents)
                .sum()
        };
        for row in rows.iter().filter(|row| row.period == period.name) {
            let found = total(&row.category);
            if found != row.used_cents {
                differences.push(format!(
                    "{}, {}: expected R$ {}, found R$ {}",
                    row.category,
                    period.name,
                    format_cents(row.used_cents),
                    format_cents(found)
                ));
            }
        }

        let sum: i64 = Category::ALL.iter().map(|category| total(category.as_str())).sum();
        let used_cents = periods::total_used_cents(uses, &deputies);
        if sum != used_cents {
            differences.push(format!(
                "{}: the categories add up to R$ {}, not to R$ {}",
                period.name,
                format_cents(sum),
                format_cents(used_cents)
            ));
        }
    }

    with_differences("reference categories", rows.len(), differences)
}

/// Compares the largest suppliers of each period, and the number and the total of all of them.
pub fn compare_suppliers(rows: &[SupplierRow], published: &[Vec<Received>]) -> Vec<Check> {
    let mut differences = Vec::new();
    for (period, suppliers) in PERIODS.iter().zip(published) {
        let found: HashMap<&str, &Received> = suppliers
            .iter()
            .map(|supplier| (supplier.cnpj.as_str(), supplier))
            .collect();
        for row in rows.iter().filter(|row| row.period == period.name) {
            let expected = (row.used_cents, row.deputy_count, row.entry_count);
            let found = found.get(row.cnpj.as_str()).map_or((0, 0, 0), |supplier| {
                (supplier.used_cents, supplier.deputy_count, supplier.entry_count)
            });
            if found != expected {
                differences.push(format!(
                    "supplier {}, {}: expected {}, found {}",
                    row.cnpj,
                    period.name,
                    describe_supplier(expected),
                    describe_supplier(found)
                ));
            }
        }
    }

    let mut checks = with_differences("reference suppliers", rows.len(), differences);
    for ((period, suppliers), (companies, expected_cents)) in PERIODS.iter().zip(published).zip(COMPANIES) {
        let used_cents: i64 = suppliers.iter().map(|supplier| supplier.used_cents).sum();
        let passed = (suppliers.len(), used_cents) == (companies, expected_cents);
        let mut text = format!(
            "{}: {} companies, R$ {} received",
            period.name,
            suppliers.len(),
            format_cents(used_cents)
        );
        if !passed {
            text += &format!(" (expected {companies} and R$ {})", format_cents(expected_cents));
        }
        checks.push(Check {
            outcome: if passed { Outcome::Passed } else { Outcome::Different },
            text,
        });
    }

    checks
}

fn describe_supplier((used_cents, deputies, entries): (i64, i64, i64)) -> String {
    format!(
        "R$ {} from {deputies} deputies in {entries} entries",
        format_cents(used_cents)
    )
}

/// One line with the counts, and one more for each difference.
fn with_differences(name: &str, rows: usize, differences: Vec<String>) -> Vec<Check> {
    let outcome = if differences.is_empty() {
        Outcome::Passed
    } else {
        Outcome::Different
    };
    let summary = format!("{name}: {rows} rows, {} differences", differences.len());

    std::iter::once((outcome, summary))
        .chain(differences.into_iter().map(|text| (Outcome::Different, text)))
        .map(|(outcome, text)| Check { outcome, text })
        .collect()
}

fn describe((days, base_quota_cents, used_cents): (i64, i64, i64)) -> String {
    format!(
        "{days} days, quota R$ {}, used R$ {}",
        format_cents(base_quota_cents),
        format_cents(used_cents)
    )
}

/// How many people were deputies in the period, how many of them are ranked, and the total used by
/// the deputies of the legislature.
fn summarize(period: &Period, uses: &[PeriodUse], legislature_deputies: &BTreeSet<i32>) -> Check {
    let deputies = periods::deputies(uses).len();
    let ranked = uses
        .iter()
        .filter(|person| person.is_eligible(MIN_EXERCISE_DAYS))
        .count();
    let used_cents = periods::total_used_cents(uses, legislature_deputies);
    let mut text = format!(
        "{}: {deputies} in office, {ranked} ranked, R$ {} used",
        period.name,
        format_cents(used_cents)
    );
    let passed = (deputies, ranked, used_cents) == (period.deputies, period.ranked, period.used_cents);
    if !passed {
        text += &format!(
            " (expected {}, {} and R$ {})",
            period.deputies,
            period.ranked,
            format_cents(period.used_cents)
        );
    }

    Check {
        outcome: if passed { Outcome::Passed } else { Outcome::Different },
        text,
    }
}
