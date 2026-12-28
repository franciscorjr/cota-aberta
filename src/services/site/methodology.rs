//! The numbers of the methodology page, which are never written by hand in it.

use cota_core::ranking::PeriodUse;
use laravel::time::civil::{self, Date};
use serde::Serialize;

use super::quotas::{self, Row};
use super::states;

const EXAMPLE_STATE: &str = "GO";
const EXAMPLE_YEAR: i16 = 2025;
const EXAMPLE_USED_CENTS: i64 = 37_360_000;
const MONTHS: i64 = 12;

/// An invented deputy who was in office for the whole year.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub of_state: &'static str,
    pub year: i16,
    pub months: i64,
    pub monthly_cents: i64,
    pub used_cents: i64,
    pub base_quota_cents: i64,
    pub share: i64,
}

/// The monthly amounts of each state, with a column for each time they changed.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct QuotaTable {
    pub columns: Vec<QuotaColumn>,
    pub states: Vec<StateQuotas>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuotaColumn {
    /// The year and the month it starts.
    pub since: (i16, i8),
    /// The last month before the next one, or the last one of the newest table once it has an end.
    pub until: Option<(i16, i8)>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct StateQuotas {
    pub name: &'static str,
    /// In the order of the columns.
    pub cents: Vec<Option<i64>>,
}

pub async fn build() -> laravel::Result<(Option<Example>, QuotaTable)> {
    let rows = quotas::rows().await?;

    Ok((example(&rows), table(&rows)))
}

fn example(rows: &[Row]) -> Option<Example> {
    let year = (civil::date(EXAMPLE_YEAR, 1, 1), civil::date(EXAMPLE_YEAR, 12, 31));
    let quota = rows.iter().find(|row| {
        row.state == EXAMPLE_STATE && row.valid_from <= year.0 && row.valid_until.is_none_or(|day| year.1 <= day)
    })?;
    let totals = PeriodUse {
        base_quota_cents: quota.monthly_cents * MONTHS,
        used_cents: EXAMPLE_USED_CENTS,
        ..PeriodUse::default()
    };

    Some(Example {
        of_state: states::of(EXAMPLE_STATE)?,
        year: EXAMPLE_YEAR,
        months: MONTHS,
        monthly_cents: quota.monthly_cents,
        used_cents: totals.used_cents,
        base_quota_cents: totals.base_quota_cents,
        share: totals.share_tenths()?,
    })
}

fn table(rows: &[Row]) -> QuotaTable {
    let mut starts: Vec<Date> = rows.iter().map(|row| row.valid_from).collect();
    starts.sort_unstable();
    starts.dedup();
    let month = |day: Date| (day.year(), day.month());
    let end = |start: Date| rows.iter().find(|row| row.valid_from == start)?.valid_until;

    QuotaTable {
        columns: starts
            .iter()
            .enumerate()
            .map(|(index, start)| QuotaColumn {
                since: month(*start),
                until: starts
                    .get(index + 1)
                    .and_then(|next| next.yesterday().ok())
                    .or_else(|| end(*start))
                    .map(month),
            })
            .collect(),
        states: states::STATES
            .iter()
            .map(|(code, name, ..)| StateQuotas {
                name,
                cents: starts
                    .iter()
                    .map(|start| {
                        rows.iter()
                            .find(|row| row.state == *code && row.valid_from == *start)
                            .map(|row| row.monthly_cents)
                    })
                    .collect(),
            })
            .collect(),
    }
}
