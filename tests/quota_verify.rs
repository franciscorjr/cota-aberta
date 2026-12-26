#[path = "support/chamber.rs"]
mod chamber;

use std::collections::{BTreeMap, HashMap};

use app::services::reference::{
    CategoryRow, Check, LimitStatus, Outcome, PERIODS, Published, PublishedRange, RangeRow, RankingRow, category_rows,
    compare, compare_categories, compare_ranges, compare_ranking, compare_suppliers, official_limits, range_rows,
    ranking_rows, reference_rows, supplier_rows,
};
use app::services::suppliers::Received;
use chamber::{rows, serve};
use cota_core::quota::MONTH_UNITS;
use cota_core::ranking::{Direction, Measure, PeriodUse, rank};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

/// A version that agrees with every reference. Each limit's whole quota is in January.
fn reference_version() -> Published {
    let rows = reference_rows().unwrap();

    Published {
        quotas: official_limits()
            .unwrap()
            .iter()
            .map(|limit| ((limit.deputy_id, limit.year, 1), limit.base_quota_cents))
            .collect::<HashMap<_, _>>(),
        periods: PERIODS
            .iter()
            .map(|period| {
                let rows = rows.iter().filter(|row| row.period == period.name);

                rows.map(|row| PeriodUse {
                    deputy_id: row.deputy_id,
                    exercise_days: row.exercise_days,
                    month_units: 0,
                    base_quota_cents: row.base_quota_cents,
                    used_cents: row.used_cents,
                })
                .collect()
            })
            .collect(),
        categories: vec![Vec::new(); PERIODS.len()],
    }
}

/// Two invented deputies in 2023, and nobody in the other periods.
fn two_deputies() -> Published {
    let person = |deputy_id, used_cents| PeriodUse {
        deputy_id,
        exercise_days: 334,
        month_units: 11 * MONTH_UNITS,
        base_quota_cents: 1_100_000,
        used_cents,
    };
    let mut periods = vec![Vec::new(); PERIODS.len()];
    periods[0] = vec![person(1, 1100), person(2, 3300)];
    periods[4] = periods[0].clone();
    let mut categories = vec![Vec::new(); PERIODS.len()];
    categories[0] = vec![
        (1, "fuel".into(), 1100),
        (2, "fuel".into(), 3000),
        (2, "other".into(), 300),
        // Someone without a mandate, who is never in the totals.
        (3, "fuel".into(), 77),
    ];
    categories[4] = categories[0].clone();

    Published {
        quotas: HashMap::new(),
        periods,
        categories,
    }
}

fn texts(checks: &[Check]) -> Vec<&str> {
    checks.iter().map(|check| check.text.as_str()).collect()
}

#[test]
fn positions_and_averages_are_compared() {
    let row = |deputy_id, position, reverse, monthly_average_cents| RankingRow {
        period: "2023".into(),
        deputy_id,
        highest_share: position,
        lowest_share: reverse,
        highest_total: position,
        highest_average: position,
        monthly_average_cents,
    };
    let mut published = two_deputies();
    published.periods[4].clear();

    let checks = compare_ranking(&[row(1, 2, 1, 100), row(2, 1, 2, 300)], &published);
    assert_eq!(texts(&checks), ["reference ranking: 2 rows, 0 differences"]);
    assert_eq!(checks[0].outcome, Outcome::Passed);

    let checks = compare_ranking(&[row(1, 2, 1, 101), row(9, 1, 2, 300)], &published);
    assert_eq!(
        texts(&checks),
        [
            "reference ranking: 2 rows, 3 differences",
            "deputy 1, 2023: expected positions 2, 1, 2 and 2, average R$ 1.01, \
             found positions 2, 1, 2 and 2, average R$ 1.00",
            "deputy 9, 2023: expected positions 1, 2, 1 and 1, average R$ 3.00, found no position",
            "deputy 2, 2023: not in the reference ranking",
        ]
    );
    assert!(checks.iter().all(|check| check.outcome == Outcome::Different));
}

#[test]
fn every_position_of_the_ranges_comes_from_its_totals() {
    let rows = range_rows().unwrap();
    let mut published: BTreeMap<_, PublishedRange> = BTreeMap::new();
    let key = |row: &RangeRow| (row.first_month.clone(), row.last_month.clone(), row.expense.clone());
    for row in &rows {
        published.entry(key(row)).or_default().uses.push(PeriodUse {
            deputy_id: row.deputy_id,
            exercise_days: row.exercise_days,
            used_cents: row.used_cents,
            ..PeriodUse::default()
        });
    }
    assert_eq!(published.len(), 8);
    let positions = |row: &RangeRow| (row.highest_total, row.lowest_total);
    for (range, PublishedRange { uses, .. }) in &published {
        let of_range: HashMap<_, _> = rows
            .iter()
            .filter(|row| key(row) == *range)
            .map(|row| (row.deputy_id, positions(row)))
            .collect();
        let highest = rank(uses, Measure::TotalUsed, Direction::HighestUse, 1);
        let lowest = rank(uses, Measure::TotalUsed, Direction::LowestUse, 1);
        assert_eq!(highest.len(), of_range.len());
        assert!(
            highest.iter().all(|one| of_range[&one.deputy_id].0 == one.position),
            "{range:?}"
        );
        assert!(
            lowest.iter().all(|one| of_range[&one.deputy_id].1 == one.position),
            "{range:?}"
        );
    }
}

#[test]
fn a_correction_of_the_chamber_is_named_in_a_range() {
    let row = |deputy_id, used_cents, highest_total, lowest_total| RangeRow {
        first_month: "2025-04".into(),
        last_month: "2025-04".into(),
        expense: None,
        deputy_id,
        exercise_days: 30,
        used_cents,
        highest_total,
        lowest_total,
        highest_average: highest_total,
        monthly_average_cents: used_cents,
    };
    let person = |deputy_id, exercise_days, used_cents| PeriodUse {
        deputy_id,
        exercise_days,
        month_units: MONTH_UNITS,
        base_quota_cents: 0,
        used_cents,
    };
    let uses = vec![person(1, 30, 100), person(2, 30, 300), person(3, 29, 900)];
    let published = BTreeMap::from([(
        ("2025-04".into(), "2025-04".into(), None),
        PublishedRange { uses, min_days: 30 },
    )]);

    let checks = compare_ranges(&[row(1, 100, 2, 1), row(2, 300, 1, 2)], &published);
    assert_eq!(texts(&checks), ["reference ranges: 2 rows, 0 differences"]);
    assert_eq!(checks[0].outcome, Outcome::Passed);

    let checks = compare_ranges(&[row(1, 101, 2, 1), row(9, 300, 1, 2)], &published);
    assert_eq!(
        texts(&checks),
        [
            "reference ranges: 2 rows, 3 differences",
            "deputy 1, 2025-04 to 2025-04, every expense: expected 30 days, used R$ 1.01, positions 2, 1 and 2, \
             average R$ 1.01, found 30 days, used R$ 1.00, positions 2, 1 and 2, average R$ 1.00",
            "deputy 9, 2025-04 to 2025-04, every expense: expected 30 days, used R$ 3.00, positions 1, 2 and 1, \
             average R$ 3.00, found no position",
            "deputy 2, 2025-04 to 2025-04, every expense: not in the reference",
        ]
    );
    assert!(checks.iter().all(|check| check.outcome == Outcome::SourceChanged));
}

#[test]
fn categories_are_compared_and_added_up() {
    let row = |category: &str, used_cents| CategoryRow {
        period: "2023".into(),
        category: category.into(),
        used_cents,
    };
    let mut published = two_deputies();

    let checks = compare_categories(&[row("fuel", 4100), row("other", 300)], &published);
    assert_eq!(texts(&checks), ["reference categories: 2 rows, 0 differences"]);

    published.categories[0].pop();
    published.categories[0].pop();
    let checks = compare_categories(&[row("fuel", 4100), row("other", 300)], &published);
    assert_eq!(
        texts(&checks),
        [
            "reference categories: 2 rows, 2 differences",
            "other, 2023: expected R$ 3.00, found R$ 0.00",
            "2023: the categories add up to R$ 41.00, not to R$ 44.00",
        ]
    );
}

#[test]
fn suppliers_are_compared() {
    let published: Vec<Vec<Received>> = PERIODS
        .iter()
        .map(|period| {
            let rows = supplier_rows().unwrap().into_iter();

            rows.filter(|row| row.period == period.name)
                .map(|row| Received {
                    cnpj: row.cnpj,
                    used_cents: row.used_cents,
                    deputy_count: row.deputy_count,
                    entry_count: row.entry_count,
                })
                .collect()
        })
        .collect();
    let rows = supplier_rows().unwrap();

    let checks = compare_suppliers(&rows, &published);
    assert_eq!(checks[0].text, "reference suppliers: 500 rows, 0 differences");
    assert_eq!(checks[0].outcome, Outcome::Passed);
    // Only the largest ones are here, so the count and the total of all of them differ.
    assert_eq!(checks.len(), 6);
    assert!(checks[1].text.starts_with("2023: 100 companies, R$ "));
    assert!(checks[1..].iter().all(|check| check.outcome == Outcome::Different));

    let mut changed = published.clone();
    changed[0][0].deputy_count += 1;
    changed[4].remove(0);
    let checks = compare_suppliers(&rows, &changed);
    assert_eq!(checks[0].text, "reference suppliers: 500 rows, 2 differences");
    assert!(checks[2].text.ends_with("found R$ 0.00 from 0 deputies in 0 entries"));
}

#[test]
fn the_years_add_up_to_the_legislature() {
    let (years, legislature) = PERIODS.split_at(4);

    assert_eq!(
        years.iter().map(|period| period.used_cents).sum::<i64>(),
        legislature[0].used_cents
    );
}

fn problems(published: &Published) -> Vec<Check> {
    let mut checks = compare(&official_limits().unwrap(), &reference_rows().unwrap(), published);
    checks.retain(|check| check.outcome != Outcome::Passed);

    checks
}

#[test]
fn the_references_are_embedded() {
    let limits = official_limits().unwrap();
    let count = |status| limits.iter().filter(|limit| limit.status == status).count();

    assert_eq!(count(LimitStatus::Match), 13);
    assert_eq!(count(LimitStatus::OfficialAbove), 14);
    assert_eq!(count(LimitStatus::HandoverDay), 1);
    assert_eq!(reference_rows().unwrap().len(), 2944);
    assert_eq!(ranking_rows().unwrap().len(), 2789);
    assert_eq!(category_rows().unwrap().len(), 35);
    assert_eq!(supplier_rows().unwrap().len(), 500);
    assert_eq!(range_rows().unwrap().len(), 4115);
}

#[test]
fn a_version_equal_to_the_references_passes() {
    let checks = compare(
        &official_limits().unwrap(),
        &reference_rows().unwrap(),
        &reference_version(),
    );

    assert!(
        checks.iter().all(|check| check.outcome == Outcome::Passed),
        "{checks:?}"
    );
    let texts: Vec<_> = checks.iter().map(|check| check.text.as_str()).collect();
    assert_eq!(
        texts[..4],
        [
            "limits equal to the base quota: 13 of 13",
            "limits above the base quota: 14 of 14",
            "limits that differ by a handover day: 1 of 1",
            "reference calculation: 2944 rows, 0 differences",
        ]
    );
    assert_eq!(texts[8], "57: 647 in office, 631 ranked, R$ 920370343.69 used");
}

#[test]
fn only_the_limits_of_the_unfinished_year_are_warnings() {
    let limits = official_limits().unwrap();
    let mut warnings = Vec::new();

    for limit in &limits {
        let mut published = reference_version();
        *published.quotas.get_mut(&(limit.deputy_id, limit.year, 1)).unwrap() += 1;
        let problems = problems(&published);

        // The group and the limit itself.
        assert_eq!(problems.len(), 2);
        assert_eq!(problems[0].outcome, problems[1].outcome);
        match problems[0].outcome {
            Outcome::Warning => warnings.push(limit.deputy_id),
            outcome => assert_eq!(outcome, Outcome::Failed),
        }
    }

    assert_eq!(warnings, [73604, 74428, 160527, 209787]);
}

#[test]
fn a_failure_is_never_hidden_by_a_warning() {
    let mut published = reference_version();
    *published.quotas.get_mut(&(73604, 2026, 1)).unwrap() += 1;
    *published.quotas.get_mut(&(74044, 2026, 1)).unwrap() += 1;

    let problems = problems(&published);

    assert_eq!(problems[0].outcome, Outcome::Failed);
    assert_eq!(problems[0].text, "limits equal to the base quota: 11 of 13");
}

#[test]
fn months_after_the_last_one_are_left_out() {
    let mut published = reference_version();
    // The limit of this deputy ends in October.
    published.quotas.insert((74044, 2026, 11), 1);
    assert!(problems(&published).is_empty());

    published.quotas.insert((74044, 2026, 10), 1);
    assert_eq!(problems(&published)[0].outcome, Outcome::Failed);
}

#[test]
fn differences_from_the_reference_calculation_are_listed_by_deputy() {
    let mut published = reference_version();
    published.periods[0][0].exercise_days -= 1;
    published.periods[1].push(PeriodUse {
        deputy_id: 1,
        exercise_days: 10,
        ..PeriodUse::default()
    });
    // Someone without a mandate is expected to be missing.
    published.periods[4].push(PeriodUse {
        deputy_id: 2,
        used_cents: -100,
        ..PeriodUse::default()
    });

    let problems = problems(&published);

    assert!(problems.iter().all(|check| check.outcome == Outcome::Different));
    let texts: Vec<_> = problems.iter().map(|check| check.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "reference calculation: 2944 rows, 2 differences",
            "deputy 62881, 2023: expected 334 days, quota R$ 530701.27, used R$ 522110.96, \
             found 333 days, quota R$ 530701.27, used R$ 522110.96",
            "deputy 1, 2024: not in the reference",
            "2024: 581 in office, 558 ranked, R$ 253022491.40 used (expected 580, 558 and R$ 253022491.40)",
        ]
    );
}

#[laravel::test]
async fn verifying_needs_a_version_with_a_registry(app: Application) -> laravel::Result<()> {
    app.command("quota:verify").await.assert_exit_code(1);

    app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
    let _disk = storage::fake("local")?;
    let _http = serve(&[(2023, &rows(2023, 3))]);
    app.command("expenses:import").await.assert_successful();
    // Invented deputies have no official limits.
    app.command("quota:verify")
        .await
        .assert_exit_code(1)
        .assert_output_contains("[FAILED] limits equal to the base quota: 0 of 13")
        .assert_output_contains("[SOURCE CHANGED] reference ranges: 4115 rows, ")
        .assert_output_contains("[DIFFERENT] 2023: 513 in office, 513 ranked")
        .assert_output_contains("Deputies in office by day: from 513 on 2023-02-01 to 513 on ");

    db::query!("UPDATE snapshots SET registry_import_id = NULL")
        .update()
        .await?;
    app.command("quota:verify").await.assert_exit_code(1);

    Ok(())
}
