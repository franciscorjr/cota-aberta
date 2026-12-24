use std::collections::BTreeMap;

use cota_core::{category, period};
use laravel::db;

use super::errors::{Rejection, Rule};
use super::runs::{Alert, Run};

const MAX_ROW_DROP_PERCENT: i64 = 2;
const MAX_TOTAL_CHANGE_PERCENT: i128 = 1;
/// An expense type with this many rows never disappears by itself.
const LASTING_TYPE_ROWS: i64 = 10;
/// With this many, it doesn't lose many of them either.
const LARGE_TYPE_ROWS: i64 = 100;
const MAX_TYPE_DROP_PERCENT: i64 = 20;

/// How many rows each of the Chamber's expense types has.
pub type TypeRows = BTreeMap<i32, i64>;

#[derive(Clone, Copy, Debug, db::FromRow)]
pub struct Totals {
    pub rows: i32,
    pub used_cents: i64,
}

/// What a year has as a whole.
#[derive(Clone, Debug)]
pub struct Content {
    pub totals: Totals,
    pub types: TypeRows,
}

/// Checks a stored year as a whole, against what was read and the version on the air.
pub fn check(
    run: &Run,
    year: i32,
    csv_sha256: &str,
    read_rows: i32,
    stored: &Content,
    current: Option<&Content>,
) -> Result<(), Rejection> {
    let types = &stored.types;
    let stored = &stored.totals;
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

    // The Chamber may leave a whole type out of the file, which says more than how many rows are missing...
    check_types(types, &current.types)?;
    let current = &current.totals;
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

fn check_types(stored: &TypeRows, current: &TypeRows) -> Result<(), Rejection> {
    let drops: Vec<_> = current
        .iter()
        .map(|(code, before)| (code, *before, stored.get(code).copied().unwrap_or_default()))
        .filter(|(_, before, after)| {
            let is_gone = *before >= LASTING_TYPE_ROWS && *after == 0;
            let is_smaller = *before >= LARGE_TYPE_ROWS && after * 100 < before * (100 - MAX_TYPE_DROP_PERCENT);

            is_gone || is_smaller
        })
        .map(|(code, before, after)| format!("type {code} fell from {before} to {after} rows"))
        .collect();

    if drops.is_empty() {
        Ok(())
    } else {
        Err(Rejection::new(Rule::TypeDrop, drops.join(", ")))
    }
}

fn check_empty(run: &Run, year: i32, stored: &Totals) -> Result<(), Rejection> {
    if stored.rows == 0 && !run.is_new_year(year) {
        return Err(Rejection::new(Rule::Empty, "the file has no rows"));
    }

    Ok(())
}

/// What is worth checking in a file that may be published.
pub fn alerts(year: i32, stored: &Content, current: Option<&Content>) -> Vec<Alert> {
    let codes: Vec<i32> = stored
        .types
        .keys()
        .copied()
        .filter(|code| !category::is_known(*code))
        .collect();
    let mut alerts = Vec::new();
    if stored.totals.rows == 0 {
        alerts.push(Alert::EmptyFile { year });
    }
    if !codes.is_empty() {
        alerts.push(Alert::UnknownCategories { year, codes });
    }
    let gone = current
        .iter()
        .flat_map(|current| &current.types)
        .filter(|(code, rows)| **rows < LASTING_TYPE_ROWS && !stored.types.contains_key(code));
    alerts.extend(gone.map(|(code, rows)| Alert::MissingType {
        year,
        code: *code,
        rows: *rows,
    }));

    alerts
}
