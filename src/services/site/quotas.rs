//! The base quota of each state, as the methodology and the home page show it.

use cota_core::timeline::Month;
use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

use super::states;

#[derive(Debug, db::FromRow)]
pub(super) struct Row {
    pub state: String,
    pub monthly_cents: i64,
    pub valid_from: Date,
    pub valid_until: Option<Date>,
}

/// The lowest and the highest monthly amounts in force, or of the last table that was.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Range {
    pub lowest_cents: i64,
    /// Such as `no Distrito Federal`.
    pub lowest_in: String,
    pub highest_cents: i64,
    pub highest_in: String,
    /// The last month of the table, when none is in force.
    pub until: Option<Month>,
}

pub async fn range(day: Date) -> laravel::Result<Option<Range>> {
    let rows = rows().await?;
    let is_in_force =
        |row: &Row, day: Date| row.valid_from <= day && row.valid_until.is_none_or(|last_day| day <= last_day);
    let ended = rows
        .iter()
        .filter_map(|row| row.valid_until)
        .filter(|last_day| *last_day < day)
        .max()
        .filter(|_| !rows.iter().any(|row| is_in_force(row, day)));
    let day = ended.unwrap_or(day);
    let in_force = || rows.iter().filter(|row| is_in_force(row, day));
    let lowest = in_force().min_by_key(|row| row.monthly_cents);
    let highest = in_force().max_by_key(|row| row.monthly_cents);

    Ok(lowest.zip(highest).map(|(lowest, highest)| Range {
        lowest_cents: lowest.monthly_cents,
        lowest_in: states::inside(&lowest.state).unwrap_or_default(),
        highest_cents: highest.monthly_cents,
        highest_in: states::inside(&highest.state).unwrap_or_default(),
        until: ended.map(|day| (i32::from(day.year()), day.month() as u8)),
    }))
}

pub(super) async fn rows() -> laravel::Result<Vec<Row>> {
    db::query!("SELECT state, monthly_cents, valid_from, valid_until FROM base_quotas ORDER BY state, valid_from")
        .select_as()
        .await
}
