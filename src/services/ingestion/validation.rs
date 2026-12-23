use cota_core::{category, period};
use laravel::db;

use super::errors::{Rejection, Rule};
use super::runs::{Alert, Run};

const MAX_ROW_DROP_PERCENT: i64 = 2;
const MAX_TOTAL_CHANGE_PERCENT: i128 = 1;

#[derive(Clone, Copy, Debug, db::FromRow)]
pub struct Totals {
    pub rows: i32,
    pub used_cents: i64,
}

/// Checks a stored year as a whole, against what was read and the version on the air.
pub fn check(
    run: &Run,
    year: i32,
    csv_sha256: &str,
    read_rows: i32,
    stored: &Totals,
    current: Option<&Totals>,
) -> Result<(), Rejection> {
    if stored.rows != read_rows {
        return Err(Rejection::new(
            Rule::RowCount,
            format!("{read_rows} rows were read, but {} were stored", stored.rows),
        ));
    }

    let Some(current) = current else {
        return check_empty(run, year, stored);
    };
    if run.accepts_variation_of(year, csv_sha256) {
        return check_empty(run, year, stored);
    }

    if i64::from(stored.rows) * 100 < i64::from(current.rows) * (100 - MAX_ROW_DROP_PERCENT) {
        return Err(Rejection::new(
            Rule::RowDrop,
            format!(
                "the rows fell from {} to {}, more than {MAX_ROW_DROP_PERCENT}%",
                current.rows, stored.rows
            ),
        ));
    }

    let (before, after) = (i128::from(current.used_cents), i128::from(stored.used_cents));
    if period::is_closed(year, run.date()) && (after - before).abs() * 100 > before.abs() * MAX_TOTAL_CHANGE_PERCENT {
        return Err(Rejection::new(
            Rule::TotalChange,
            format!(
                "the total of a closed year went from {before} to {after} cents, more than {MAX_TOTAL_CHANGE_PERCENT}%"
            ),
        ));
    }

    check_empty(run, year, stored)
}

fn check_empty(run: &Run, year: i32, stored: &Totals) -> Result<(), Rejection> {
    if stored.rows == 0 && !run.is_new_year(year) {
        return Err(Rejection::new(Rule::Empty, "the file has no rows"));
    }

    Ok(())
}

/// What is worth checking in a file that may be published.
pub fn alerts(year: i32, stored: &Totals, category_codes: Vec<i32>) -> Vec<Alert> {
    let codes: Vec<i32> = category_codes
        .into_iter()
        .filter(|code| !category::is_known(*code))
        .collect();
    let mut alerts = Vec::new();
    if stored.rows == 0 {
        alerts.push(Alert::EmptyFile { year });
    }
    if !codes.is_empty() {
        alerts.push(Alert::UnknownCategories { year, codes });
    }

    alerts
}
