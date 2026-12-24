//! Who was a deputy in a period, and what each one used in its settled months.

use std::collections::{BTreeMap, HashMap};

use cota_core::category::Category;
use cota_core::period::Date;
use cota_core::ranking::PeriodUse;
use cota_core::timeline::{Month, Period};
use laravel::db;
use laravel::prelude::*;
use laravel::time::civil;
use serde::{Deserialize, Serialize};

use super::version::Version;
use crate::services::periods;
use crate::services::registry::content::date;

/// A deputy in office in a period, with the sums of its settled months.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: i32,
    pub name: String,
    pub state: String,
    pub party: String,
    /// The period the deputy's own page opens in.
    pub default_period: String,
    pub exercise_days: i64,
    pub month_units: i64,
    pub base_quota_cents: i64,
    pub used_cents: i64,
    /// In the order of [`Category::ALL`].
    pub category_cents: [i64; Category::ALL.len()],
}

impl Person {
    /// The deputy's numbers, counting only some kinds of expense when there is a filter.
    pub fn period_use(&self, categories: Option<&[Category]>) -> PeriodUse {
        PeriodUse {
            deputy_id: self.id,
            exercise_days: self.exercise_days,
            month_units: self.month_units,
            base_quota_cents: self.base_quota_cents,
            used_cents: categories.map_or(self.used_cents, |categories| {
                categories
                    .iter()
                    .map(|category| self.category_cents[*category as usize])
                    .sum()
            }),
        }
    }

    pub fn path(&self) -> String {
        path(self.id, &self.name)
    }

    /// The deputy's page in this period, which the URL only names when it isn't the default one.
    pub fn url(&self, period: Period) -> String {
        let period = period.to_string();
        if period == self.default_period {
            self.path()
        } else {
            format!("{}?periodo={period}", self.path())
        }
    }
}

/// The only address of a deputy's page.
pub fn path(id: i32, name: &str) -> String {
    format!("/deputados/{id}-{}", plain(name))
}

/// A name without accents, capitals or punctuation, for addresses and for alphabetical order.
pub fn plain(name: &str) -> String {
    name.ascii().slug()
}

/// Everyone in office in the settled months of a period. Nobody, if it has none.
pub async fn in_office(version: &Version, period: Period) -> laravel::Result<Vec<Person>> {
    let Some((first, last)) = version.timeline().settled(period) else {
        return Ok(Vec::new());
    };
    let uses = periods::uses(version.snapshot_id, first, last).await?;
    let categories = categories(version.snapshot_id, first, last).await?;
    let mandates = mandates(version.registry_import_id, period, last).await?;
    let mut names = names(version.registry_import_id).await?;
    let defaults = default_periods(version).await?;

    uses.into_iter()
        .filter(PeriodUse::is_deputy)
        .map(|person| {
            let id = person.deputy_id;
            let incomplete = || laravel::Error::msg(format!("deputy {id} is not complete in the registry"));
            let (state, party) = mandates.get(&id).cloned().ok_or_else(incomplete)?;

            Ok(Person {
                id,
                name: names.remove(&id).ok_or_else(incomplete)?,
                state,
                party,
                default_period: defaults.get(&id).ok_or_else(incomplete)?.to_string(),
                exercise_days: person.exercise_days,
                month_units: person.month_units,
                base_quota_cents: person.base_quota_cents,
                used_cents: person.used_cents,
                category_cents: categories.get(&id).copied().unwrap_or_default(),
            })
        })
        .collect()
}

async fn names(registry_import_id: i64) -> laravel::Result<HashMap<i32, String>> {
    let names: Vec<(i32, String)> =
        db::query!("SELECT deputy_id, name FROM deputies WHERE registry_import_id = {registry_import_id}")
            .select_as()
            .await?;

    Ok(names.into_iter().collect())
}

async fn categories(snapshot_id: i64, first: Month, last: Month) -> laravel::Result<HashMap<i32, [i64; 7]>> {
    let ((first_year, first_month), (last_year, last_month)) = (first, last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let rows: Vec<(i32, String, i64)> = db::query!(
        "SELECT deputy_id, category, sum(used_cents)::bigint FROM category_months
         WHERE snapshot_id = {snapshot_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
         GROUP BY deputy_id, category"
    )
    .select_as()
    .await?;

    let mut categories: HashMap<i32, [i64; 7]> = HashMap::new();
    for (deputy_id, code, used_cents) in rows {
        let category =
            Category::from_code(&code).ok_or_else(|| laravel::Error::msg(format!("unknown category {code}")))?;
        categories.entry(deputy_id).or_default()[category as usize] = used_cents;
    }

    Ok(categories)
}

/// The state of each deputy in the period's legislature, and the party on the last day in office
/// until the end of the period's last settled month.
async fn mandates(
    registry_import_id: i64,
    period: Period,
    last: Month,
) -> laravel::Result<HashMap<i32, (String, String)>> {
    let legislature = period.legislature();
    let terms: Vec<(i32, String, civil::Date, Option<civil::Date>)> = db::query!(
        "SELECT deputy_id, state, first_day, last_day FROM deputy_terms
         WHERE registry_import_id = {registry_import_id} AND legislature = {legislature}"
    )
    .select_as()
    .await?;
    let end = Date::last_of_month(last.0, last.1);
    let mut last_days: BTreeMap<i32, (String, Date)> = BTreeMap::new();
    for (deputy_id, state, first_day, last_day) in terms {
        if date(first_day) > end {
            continue;
        }
        let last_day = last_day.map_or(end, |day| date(day).min(end));
        let entry = last_days.entry(deputy_id).or_insert((state, last_day));
        entry.1 = entry.1.max(last_day);
    }

    let mut parties: HashMap<i32, Vec<(String, Date)>> = HashMap::new();
    for (deputy_id, party, first_day) in party_rows(registry_import_id).await? {
        parties.entry(deputy_id).or_default().push((party, date(first_day)));
    }

    Ok(last_days
        .into_iter()
        .filter_map(|(deputy_id, (state, day))| {
            let party = parties
                .get(&deputy_id)?
                .iter()
                .rev()
                .find(|(_, first_day)| *first_day <= day)?
                .0
                .clone();

            Some((deputy_id, (state, party)))
        })
        .collect())
}

/// The parties of each deputy, from the oldest to the newest.
async fn party_rows(registry_import_id: i64) -> laravel::Result<Vec<(i32, String, civil::Date)>> {
    db::query!(
        "SELECT deputy_id, party, first_day FROM deputy_parties
         WHERE registry_import_id = {registry_import_id} ORDER BY deputy_id, first_day"
    )
    .select_as()
    .await
}

async fn default_periods(version: &Version) -> laravel::Result<HashMap<i32, Period>> {
    let snapshot_id = version.snapshot_id;
    let rows: Vec<(i32, i16, i16)> = db::query!(
        "SELECT deputy_id, year, month FROM deputy_months
         WHERE snapshot_id = {snapshot_id} AND exercise_days > 0"
    )
    .select_as()
    .await?;
    let mut months: HashMap<i32, Vec<Month>> = HashMap::new();
    for (deputy_id, year, month) in rows {
        months
            .entry(deputy_id)
            .or_default()
            .push((i32::from(year), month as u8));
    }
    let timeline = version.timeline();

    Ok(months
        .into_iter()
        .filter_map(|(deputy_id, months)| Some((deputy_id, timeline.default_period_of(&months)?)))
        .collect())
}
