//! The expenses of a deputy, as the Chamber published them.

use std::collections::HashMap;

use cota_core::category::{ASSIGNED_CODES, Category};
use cota_core::supplier;
use cota_core::timeline::{Month, Timeline};
use laravel::db;
use laravel::time::civil::{self, DateTime};
use serde::Serialize;

/// The only place invoices are linked to.
const INVOICES: &str = "https://www.camara.leg.br/";
/// Words of the Chamber's upper case names that keep some of it.
const PROPER: [(&str, &str); 3] = [
    ("sigepa", "SIGEPA"),
    ("rpa", "RPA"),
    ("distrito federal", "Distrito Federal"),
];

#[derive(Clone, Copy, Debug)]
pub struct ExpenseScope {
    pub snapshot_id: i64,
    pub deputy_id: i32,
    pub first: Month,
    pub last: Month,
    pub category: Option<Category>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    pub kind: String,
    pub supplier: String,
    /// A CNPJ or a masked CPF. Suppliers without a CNPJ have none.
    pub document: Option<String>,
    pub year: i32,
    pub month: u8,
    pub issued_on: Option<civil::Date>,
    pub used_cents: i64,
    pub invoice_url: Option<String>,
    /// Whether its month isn't settled.
    pub is_partial: bool,
}

#[derive(db::FromRow)]
struct Row {
    category_name: String,
    supplier_name: String,
    supplier_document: String,
    year: i16,
    month: i16,
    issued_at: Option<DateTime>,
    used_cents: i64,
    source_url: Option<String>,
}

/// From the newest month to the oldest. In a month, by the date of the invoice, and the ones
/// without it at the end.
pub async fn list(
    scope: ExpenseScope,
    timeline: &Timeline,
    limit: usize,
    offset: usize,
) -> laravel::Result<Vec<Expense>> {
    let ExpenseScope {
        snapshot_id, deputy_id, ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let (codes, are_excluded) = codes(scope.category);
    let (limit, offset) = (limit as i64, offset as i64);
    let rows: Vec<Row> = db::query!(
        "SELECT category_name, supplier_name, supplier_document, year, month, issued_at, used_cents, source_url
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
           AND (category_code IN ({...codes})) <> {are_excluded}
         ORDER BY year DESC, month DESC, issued_at DESC NULLS LAST, import_id, row_number
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let month = (i32::from(row.year), row.month as u8);

            Expense {
                kind: kind(&row.category_name),
                supplier: row.supplier_name,
                document: supplier::readable(&row.supplier_document),
                year: month.0,
                month: month.1,
                issued_on: row.issued_at.map(DateTime::date),
                used_cents: row.used_cents,
                invoice_url: invoice_url(row.source_url),
                is_partial: !timeline.is_settled(month),
            }
        })
        .collect())
}

pub fn invoice_url(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with(INVOICES))
}

/// The sums of the expenses of a scope, and how many there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub count: usize,
    pub settled_cents: i64,
    pub partial_cents: i64,
}

pub async fn totals(scope: ExpenseScope, timeline: &Timeline) -> laravel::Result<Totals> {
    let ExpenseScope {
        snapshot_id, deputy_id, ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let (codes, are_excluded) = codes(scope.category);
    let rows: Vec<(i16, i16, i64, i64)> = db::query!(
        "SELECT year, month, count(*), sum(used_cents)::bigint
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
           AND (category_code IN ({...codes})) <> {are_excluded}
         GROUP BY year, month"
    )
    .select_as()
    .await?;

    let mut totals = Totals::default();
    for (year, month, count, used_cents) in rows {
        totals.count += count as usize;
        if timeline.is_settled((i32::from(year), month as u8)) {
            totals.settled_cents += used_cents;
        } else {
            totals.partial_cents += used_cents;
        }
    }

    Ok(totals)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Supplier {
    pub name: String,
    pub document: Option<String>,
    pub used_cents: i64,
}

/// Who received the most, with the name of each one's newest expense.
pub async fn top_suppliers(scope: ExpenseScope, count: usize) -> laravel::Result<Vec<Supplier>> {
    let ExpenseScope {
        snapshot_id, deputy_id, ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let rows: Vec<(String, String, i64)> = db::query!(
        "SELECT supplier_document, supplier_name, used_cents
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
         ORDER BY year DESC, month DESC, issued_at DESC NULLS LAST, import_id, row_number"
    )
    .select_as()
    .await?;

    let mut suppliers: HashMap<_, (&str, i64)> = HashMap::new();
    for (document, name, used_cents) in &rows {
        let supplier = suppliers.entry(supplier::key(document, name)).or_insert((name, 0));
        supplier.1 += used_cents;
    }
    let mut suppliers: Vec<_> = suppliers
        .into_iter()
        .filter(|(_, (_, used_cents))| *used_cents > 0)
        .map(|((document, _), (name, used_cents))| Supplier {
            name: name.into(),
            document: supplier::readable(document),
            used_cents,
        })
        .collect();
    suppliers.sort_by(|left, right| {
        right
            .used_cents
            .cmp(&left.used_cents)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.document.cmp(&right.document))
    });
    suppliers.truncate(count);

    Ok(suppliers)
}

/// The Chamber's codes of a category, and whether they are the ones to leave out. The last category
/// has every code without another one, even those the Chamber still has to create.
fn codes(category: Option<Category>) -> (Vec<i32>, bool) {
    let assigned = |wanted: &dyn Fn(Category) -> bool| {
        ASSIGNED_CODES
            .iter()
            .filter(|(_, category)| wanted(*category))
            .map(|(code, _)| *code)
            .collect()
    };

    match category {
        // Leaves out a code that doesn't exist, because the list can't be empty...
        None => (vec![i32::MIN], true),
        Some(Category::Other) => (assigned(&|category| category != Category::Other), true),
        Some(wanted) => (assigned(&|category| category == wanted), false),
    }
}

/// The Chamber's name of a kind of expense, without the capitals.
pub fn kind(name: &str) -> String {
    let mut text = name.trim().trim_end_matches('.').to_lowercase().replace(" ,", ", ");
    for (lower, proper) in PROPER {
        text = text.replace(lower, proper);
    }
    let mut chars = text.chars();

    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_lose_the_capitals() {
        for (name, expected) in [
            ("COMBUSTÍVEIS E LUBRIFICANTES.", "Combustíveis e lubrificantes"),
            ("PASSAGEM AÉREA - SIGEPA", "Passagem aérea - SIGEPA"),
            (
                "HOSPEDAGEM ,EXCETO DO PARLAMENTAR NO DISTRITO FEDERAL.",
                "Hospedagem, exceto do parlamentar no Distrito Federal",
            ),
            ("", ""),
        ] {
            assert_eq!(kind(name), expected);
        }
    }
}
