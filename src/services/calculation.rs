//! Calculates what a version shows: the days in office, the base quota and the use of each month.

use std::collections::{BTreeMap, BTreeSet};

use cota_core::category::{ASSIGNED_CODES, Category};
use cota_core::exercise::{self, Term};
use cota_core::period::{self, Date, legislature_days};
use cota_core::quota::{self, MonthlyQuota};
use cota_core::timeline::Month;
use laravel::db::{self, AssertSqlSafe, values};
use laravel::time::civil;
use sha2::{Digest, Sha256};

use crate::services::ingestion::runs::Alert;
use crate::services::registry::content::date;
use crate::services::registry::parts::FIRST_LEGISLATURE;
use crate::support::hex;

pub const BLOCK_ROWS: usize = 1_000;

#[derive(Debug, thiserror::Error)]
#[error("{state} has no base quota for {year}-{month:02}")]
pub struct NoBaseQuota {
    pub state: String,
    pub year: i32,
    pub month: u8,
}

/// The base quota tables, with the SHA-256 that tells when they change.
pub struct BaseQuotas {
    pub sha256: String,
    quotas: Vec<MonthlyQuota>,
}

impl BaseQuotas {
    pub async fn load() -> laravel::Result<Self> {
        let rows: Vec<(String, i64, civil::Date, Option<civil::Date>)> = db::query!(
            "SELECT state, monthly_cents, valid_from, valid_until FROM base_quotas ORDER BY state, valid_from"
        )
        .select_as()
        .await?;
        let sha256 = hex(&Sha256::digest(serde_json::to_vec(&rows)?));
        let quotas = rows
            .into_iter()
            .map(|(state, monthly_cents, valid_from, valid_until)| MonthlyQuota {
                state,
                monthly_cents,
                valid_from: date(valid_from),
                valid_until: valid_until.map(date),
            })
            .collect();

        Ok(Self { sha256, quotas })
    }

    /// The months of a version made on a day. The ones after the last table stay out, because their base
    /// quota would be a guess. A table that is missing before the last one is an error.
    pub fn reach(&self, day: Date) -> Reach {
        let covered_until = quota::covered_until(&self.quotas).filter(|last| *last < (day.year, day.month));

        Reach { day, covered_until }
    }

    fn prorated(&self, state: &str, year: i32, month: u8, exercise_days: u8) -> Result<i64, NoBaseQuota> {
        let monthly_cents = quota::monthly_cents(&self.quotas, state, year, month).ok_or_else(|| NoBaseQuota {
            state: state.into(),
            year,
            month,
        })?;

        Ok(quota::prorated_cents(
            monthly_cents,
            i64::from(exercise_days),
            i64::from(period::days_in_month(year, month)),
        ))
    }
}

/// Until when a version goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// The day its rules apply to.
    pub day: Date,
    /// The last month with a base quota, only when newer months have started.
    pub covered_until: Option<Month>,
}

impl Reach {
    pub fn last_month(&self) -> Month {
        self.covered_until.unwrap_or((self.day.year, self.day.month))
    }

    /// The first day of the last settled month, once there is one.
    pub fn settled_until(&self) -> Option<Date> {
        let (year, month) = period::last_settled_month(self.day).min(self.last_month());
        let month = Date::first_of_month(year, month);

        (month >= legislature_days(FIRST_LEGISLATURE).0).then_some(month)
    }

    /// The first month that started without a base quota.
    pub fn missing_from(&self) -> Option<Month> {
        self.covered_until.map(|(year, month)| {
            let next = Date::last_of_month(year, month).next();

            (next.year, next.month)
        })
    }

    /// Leaves out the expenses of the months without a base quota. Built only from numbers.
    pub fn condition(&self) -> String {
        self.covered_until
            .map(|(year, month)| format!("AND (year, month) <= ({year}, {month})"))
            .unwrap_or_default()
    }
}

/// A deputy's state and terms in a legislature.
struct Mandate {
    state: String,
    terms: Vec<Term>,
}

/// Fills the monthly tables of a version whose imports are already recorded. The caller's
/// transaction undoes everything if it fails.
pub async fn calculate(
    snapshot_id: i64,
    registry_import_id: i64,
    quotas: &BaseQuotas,
    reach: Reach,
) -> laravel::Result<Vec<Alert>> {
    store_category_months(snapshot_id, reach).await?;
    let used = used_by_month(snapshot_id).await?;
    let mandates = mandates(registry_import_id).await?;

    let first = legislature_days(FIRST_LEGISLATURE).0;
    let mut months: BTreeSet<(i32, i32, u8)> = used.keys().copied().collect();
    for (deputy_id, legislature) in mandates.keys() {
        let in_legislature = period::months((first.year, first.month), reach.last_month())
            .filter(|(year, month)| period::legislature(*year, *month) == *legislature);
        months.extend(in_legislature.map(|(year, month)| (*deputy_id, year, month)));
    }

    let mut rows = Vec::with_capacity(BLOCK_ROWS);
    let mut without_exercise = BTreeSet::new();
    for (deputy_id, year, month) in months {
        let used_cents = used.get(&(deputy_id, year, month)).copied();
        let mandate = mandates.get(&(deputy_id, period::legislature(year, month)));
        let exercise_days = mandate.map_or(0, |mandate| exercise::exercise_days(&mandate.terms, year, month));
        if mandate.is_none() {
            without_exercise.insert(deputy_id);
        }
        // A month without days in office has no base quota, but its expenses still count...
        let base_quota_cents = match mandate {
            Some(mandate) if exercise_days > 0 => quotas.prorated(&mandate.state, year, month, exercise_days)?,
            _ if used_cents.is_none() => continue,
            _ => 0,
        };
        rows.push(values! {
            snapshot_id: snapshot_id,
            deputy_id: deputy_id,
            year: year as i16,
            month: i16::from(month),
            exercise_days: i16::from(exercise_days),
            base_quota_cents: base_quota_cents,
            used_cents: used_cents.unwrap_or_default(),
        });
        if rows.len() == BLOCK_ROWS {
            db::table("deputy_months").insert(std::mem::take(&mut rows)).await?;
        }
    }
    if !rows.is_empty() {
        db::table("deputy_months").insert(rows).await?;
    }

    Ok(if without_exercise.is_empty() {
        Vec::new()
    } else {
        vec![Alert::WithoutExercise {
            deputies: without_exercise.into_iter().collect(),
        }]
    })
}

async fn store_category_months(snapshot_id: i64, reach: Reach) -> laravel::Result<()> {
    let first = legislature_days(FIRST_LEGISLATURE).0;

    // Built only from numbers and constants. Inserting in the order of the key keeps its index small...
    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "INSERT INTO category_months (snapshot_id, deputy_id, year, month, category, used_cents)
             SELECT {snapshot_id}, deputy_id, year, month,
                    {category} AS category, sum(used_cents)
             FROM expenses
             WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
               AND deputy_id IS NOT NULL
               AND (year, month) >= ({first_year}, {first_month}) {until}
             GROUP BY deputy_id, year, month, 5
             ORDER BY deputy_id, year, month, 5",
            category = category_sql(),
            first_year = first.year,
            first_month = first.month,
            until = reach.condition(),
        )))
        .insert()
        .await?;

    Ok(())
}

/// The category of an expense, from the Chamber's code.
pub fn category_sql() -> String {
    let cases: String = ASSIGNED_CODES
        .iter()
        .map(|(code, category)| format!("WHEN {code} THEN '{}' ", category.as_str()))
        .collect();

    format!("CASE category_code {cases}ELSE '{}' END", Category::Other.as_str())
}

async fn used_by_month(snapshot_id: i64) -> laravel::Result<BTreeMap<(i32, i32, u8), i64>> {
    let rows: Vec<(i32, i16, i16, i64)> = db::query!(
        "SELECT deputy_id, year, month, sum(used_cents)::bigint FROM category_months
         WHERE snapshot_id = {snapshot_id} GROUP BY deputy_id, year, month"
    )
    .select_as()
    .await?;

    Ok(rows
        .into_iter()
        .map(|(deputy_id, year, month, used_cents)| ((deputy_id, i32::from(year), month as u8), used_cents))
        .collect())
}

async fn mandates(registry_import_id: i64) -> laravel::Result<BTreeMap<(i32, i32), Mandate>> {
    let rows: Vec<(i32, i32, String, civil::Date, Option<civil::Date>)> = db::query!(
        "SELECT deputy_id, legislature, state, first_day, last_day FROM deputy_terms
         WHERE registry_import_id = {registry_import_id} ORDER BY deputy_id, legislature, position"
    )
    .select_as()
    .await?;

    let mut mandates: BTreeMap<(i32, i32), Mandate> = BTreeMap::new();
    for (deputy_id, legislature, state, first_day, last_day) in rows {
        let mandate = mandates.entry((deputy_id, legislature)).or_insert_with(|| Mandate {
            state,
            terms: Vec::new(),
        });
        mandate.terms.push(Term {
            first_day: date(first_day),
            last_day: last_day.map(date),
            left_on: None,
        });
    }

    Ok(mandates)
}
