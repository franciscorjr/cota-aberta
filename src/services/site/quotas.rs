//! The base quota of each state, as the methodology and the home page show it.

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

/// The lowest and the highest monthly amounts in force.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Range {
    pub lowest_cents: i64,
    /// Such as `no Distrito Federal`.
    pub lowest_in: String,
    pub highest_cents: i64,
    pub highest_in: String,
}

pub async fn range(day: Date) -> laravel::Result<Option<Range>> {
    let rows = rows().await?;
    let in_force = || {
        rows.iter()
            .filter(|row| row.valid_from <= day && row.valid_until.is_none_or(|last_day| day <= last_day))
    };
    let lowest = in_force().min_by_key(|row| row.monthly_cents);
    let highest = in_force().max_by_key(|row| row.monthly_cents);

    Ok(lowest.zip(highest).map(|(lowest, highest)| Range {
        lowest_cents: lowest.monthly_cents,
        lowest_in: states::inside(&lowest.state).unwrap_or_default(),
        highest_cents: highest.monthly_cents,
        highest_in: states::inside(&highest.state).unwrap_or_default(),
    }))
}

pub(super) async fn rows() -> laravel::Result<Vec<Row>> {
    db::query!("SELECT state, monthly_cents, valid_from, valid_until FROM base_quotas ORDER BY state, valid_from")
        .select_as()
        .await
}
