//! Adds up the months of a version.

use std::collections::{BTreeMap, BTreeSet};

use cota_core::quota;
use cota_core::ranking::PeriodUse;
use laravel::db;

/// What everyone did from the first to the last month, both included. It has people who were not
/// deputies, so count and compare only through the methods of [`PeriodUse`].
pub async fn uses(snapshot_id: i64, first: (i32, u8), last: (i32, u8)) -> laravel::Result<Vec<PeriodUse>> {
    let ((first_year, first_month), (last_year, last_month)) = (first, last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let rows: Vec<(i32, i16, i16, i16, i64, i64)> = db::query!(
        "SELECT deputy_id, year, month, exercise_days, base_quota_cents, used_cents FROM deputy_months
         WHERE snapshot_id = {snapshot_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})"
    )
    .select_as()
    .await?;

    let mut uses: BTreeMap<i32, PeriodUse> = BTreeMap::new();
    for (deputy_id, year, month, exercise_days, base_quota_cents, used_cents) in rows {
        let person = uses.entry(deputy_id).or_insert_with(|| PeriodUse {
            deputy_id,
            ..PeriodUse::default()
        });
        person.exercise_days += i64::from(exercise_days);
        person.month_units += quota::month_units(exercise_days as u8, i32::from(year), month as u8);
        person.base_quota_cents += base_quota_cents;
        person.used_cents += used_cents;
    }

    Ok(uses.into_values().collect())
}

/// The use of each person and category from the first to the last month, both included.
pub async fn categories(
    snapshot_id: i64,
    first: (i32, u8),
    last: (i32, u8),
) -> laravel::Result<Vec<(i32, String, i64)>> {
    let ((first_year, first_month), (last_year, last_month)) = (first, last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));

    db::query!(
        "SELECT deputy_id, category, sum(used_cents)::bigint FROM category_months
         WHERE snapshot_id = {snapshot_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
         GROUP BY deputy_id, category"
    )
    .select_as()
    .await
}

/// Who was a deputy in the period.
pub fn deputies(uses: &[PeriodUse]) -> BTreeSet<i32> {
    uses.iter()
        .filter(|person| person.is_deputy())
        .map(|person| person.deputy_id)
        .collect()
}

/// The total of a period for the deputies of its whole legislature, including those who weren't in
/// office in the period itself. This way the years add up to the legislature.
pub fn total_used_cents(uses: &[PeriodUse], legislature_deputies: &BTreeSet<i32>) -> i64 {
    uses.iter()
        .filter(|person| legislature_deputies.contains(&person.deputy_id))
        .map(|person| person.used_cents)
        .sum()
}
