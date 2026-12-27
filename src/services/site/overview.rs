//! What all the deputies of a legislature used together.

use std::collections::HashSet;

use cota_core::category::Category;
use cota_core::ranking::share_tenths;
use cota_core::timeline::{Month, Period, Span};
use laravel::cache;
use serde::{Deserialize, Serialize};

use super::filters::{EXPENSE_FILTERS, ExpenseFilter};
use super::people::{self, LIFETIME};
use super::profile::CategoryUse;
use super::stored;
use super::version::Version;
use crate::services::periods;

/// The settled months of the newest legislature that has any.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overview {
    pub first: Month,
    pub last: Month,
    pub deputies: usize,
    pub used_cents: i64,
    /// In the order of [`Category::ALL`].
    pub category_cents: [i64; Category::ALL.len()],
}

pub async fn current(version: &Version) -> laravel::Result<Option<Overview>> {
    stored::remember(&key(version), LIFETIME, async || find(version).await).await
}

/// Stores the sums before the first visit. Needs the ones of the periods to be stored already.
pub async fn warm(version: &Version) -> laravel::Result<()> {
    cache::put(&key(version), find(version).await?, LIFETIME).await
}

fn key(version: &Version) -> String {
    format!("v{}:overview", version.snapshot_id)
}

async fn find(version: &Version) -> laravel::Result<Option<Overview>> {
    let timeline = version.timeline();
    let newest = timeline
        .legislatures()
        .into_iter()
        .rev()
        .map(Period::Legislature)
        .find_map(|period| Some((period, timeline.settled(period)?)));
    let Some((period, (first, last))) = newest else {
        return Ok(None);
    };
    let people = people::in_office(version, period).await?;

    Ok(Some(Overview {
        first,
        last,
        deputies: people.len(),
        used_cents: people.iter().map(|person| person.used_cents).sum(),
        category_cents: Category::ALL.map(|category| {
            people
                .iter()
                .map(|person| person.category_cents[category as usize])
                .sum()
        }),
    }))
}

/// What everyone who was a deputy in the legislature used in the settled months of a period or a range,
/// so that the parts add up to the legislature. Nothing is known without a settled month.
pub async fn totals(version: &Version, span: Span) -> laravel::Result<Option<[i64; Category::ALL.len()]>> {
    match span {
        Span::Period(period) => {
            let key = format!("v{}:totals:{period}", version.snapshot_id);

            stored::remember(&key, LIFETIME, async || find_totals(version, span).await).await
        }
        Span::Months(..) => find_totals(version, span).await,
    }
}

async fn find_totals(version: &Version, span: Span) -> laravel::Result<Option<[i64; Category::ALL.len()]>> {
    let Some((first, last)) = version.timeline().settled(span) else {
        return Ok(None);
    };
    let deputies: HashSet<i32> = people::in_office(version, Period::Legislature(span.legislature()))
        .await?
        .into_iter()
        .map(|person| person.id)
        .collect();
    let mut totals = [0; Category::ALL.len()];
    for (deputy_id, code, used_cents) in periods::categories(version.snapshot_id, first, last).await? {
        let category =
            Category::from_code(&code).ok_or_else(|| laravel::Error::msg(format!("unknown category {code}")))?;
        if deputies.contains(&deputy_id) {
            totals[category as usize] += used_cents;
        }
    }

    Ok(Some(totals))
}

impl Overview {
    /// The six kinds of expense of the ranking, from the most to the least used.
    pub fn categories(&self) -> Vec<CategoryUse> {
        let mut categories = EXPENSE_FILTERS.map(|filter| (filter, filter.used_cents(&self.category_cents)));
        categories.sort_by_key(|(_, used_cents)| std::cmp::Reverse(*used_cents));

        categories
            .into_iter()
            .map(|(ExpenseFilter { label, .. }, used_cents)| CategoryUse {
                label,
                used_cents,
                share: share_tenths(used_cents, self.used_cents),
                url: None,
            })
            .collect()
    }
}
