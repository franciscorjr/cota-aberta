//! The expenses of a deputy, as the Chamber published them.

use std::collections::{HashMap, HashSet};

use cota_core::category::{ASSIGNED_CODES, Category};
use cota_core::supplier;
use cota_core::timeline::{Month, Period, Timeline};
use laravel::db;
use laravel::time::civil::{self, DateTime};
use serde::Serialize;

/// The only place invoices are linked to.
const INVOICES: &str = "https://www.camara.leg.br/";
/// Phone bills, housing allowance and flights, whose invoices the Chamber doesn't publish, or almost never.
const WITHHELD_CODES: [i32; 6] = [9, 10, 40, 996, 998, 999];
/// Words of the Chamber's upper case names that keep some of it.
const PROPER: [(&str, &str); 3] = [
    ("sigepa", "SIGEPA"),
    ("rpa", "RPA"),
    ("distrito federal", "Distrito Federal"),
];

#[derive(Clone, Copy, Debug)]
pub struct ExpenseScope<'a> {
    pub snapshot_id: i64,
    pub deputy_id: i32,
    /// Where the links to the suppliers go.
    pub period: Period,
    pub first: Month,
    pub last: Month,
    /// Only these kinds of expense.
    pub categories: Option<&'static [Category]>,
    pub supplier: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    pub kind: String,
    pub supplier: String,
    /// Only companies have a page.
    pub supplier_url: Option<String>,
    /// A CNPJ or a masked CPF. Suppliers without a CNPJ have none.
    pub document: Option<String>,
    pub year: i32,
    pub month: u8,
    pub issued_on: Option<civil::Date>,
    pub used_cents: i64,
    pub invoice_url: Option<String>,
    pub is_withheld: bool,
    /// Whether its month isn't settled.
    pub is_partial: bool,
}

#[derive(db::FromRow)]
struct Row {
    category_code: i32,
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
    scope: ExpenseScope<'_>,
    timeline: &Timeline,
    limit: usize,
    offset: usize,
) -> laravel::Result<Vec<Expense>> {
    let ExpenseScope {
        snapshot_id,
        deputy_id,
        supplier,
        ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let (codes, are_excluded) = codes(scope.categories);
    let (limit, offset) = (limit as i64, offset as i64);
    let rows: Vec<Row> = db::query!(
        "SELECT category_code, category_name, supplier_name, supplier_document, year, month, issued_at, used_cents, source_url
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
           AND (category_code IN ({...codes})) <> {are_excluded}
           AND ({supplier}::text IS NULL OR supplier_document = {supplier})
         ORDER BY year DESC, month DESC, issued_at DESC NULLS LAST, import_id, row_number
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as()
    .await?;

    let links = SupplierLinks::find(scope, rows.iter().map(|row| row.supplier_document.as_str())).await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let month = (i32::from(row.year), row.month as u8);

            Expense {
                kind: kind(&row.category_name),
                supplier: row.supplier_name,
                supplier_url: links.url(&row.supplier_document),
                document: supplier::readable(&row.supplier_document),
                year: month.0,
                month: month.1,
                issued_on: row.issued_at.map(DateTime::date),
                used_cents: row.used_cents,
                is_withheld: is_withheld(row.category_code, row.source_url.as_deref()),
                invoice_url: invoice_url(row.source_url),
                is_partial: !timeline.is_settled(month),
            }
        })
        .collect())
}

pub fn invoice_url(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with(INVOICES))
}

/// Whether an expense has no invoice because of its kind, as it happens to every deputy.
pub fn is_withheld(category_code: i32, url: Option<&str>) -> bool {
    WITHHELD_CODES.contains(&category_code) && !url.is_some_and(|url| url.starts_with(INVOICES))
}

/// The sums of the expenses of a scope, and how many there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub count: usize,
    pub settled_cents: i64,
    pub partial_cents: i64,
}

pub async fn totals(scope: ExpenseScope<'_>, timeline: &Timeline) -> laravel::Result<Totals> {
    let ExpenseScope {
        snapshot_id,
        deputy_id,
        supplier,
        ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let (codes, are_excluded) = codes(scope.categories);
    let rows: Vec<(i16, i16, i64, i64)> = db::query!(
        "SELECT year, month, count(*), sum(used_cents)::bigint
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
           AND (category_code IN ({...codes})) <> {are_excluded}
           AND ({supplier}::text IS NULL OR supplier_document = {supplier})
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
    pub url: Option<String>,
    pub document: Option<String>,
    pub used_cents: i64,
}

/// Who received the most, with the name of each one's newest expense.
pub async fn top_suppliers(scope: ExpenseScope<'_>, count: usize) -> laravel::Result<Vec<Supplier>> {
    let ExpenseScope {
        snapshot_id, deputy_id, ..
    } = scope;
    let ((first_year, first_month), (last_year, last_month)) = (scope.first, scope.last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let (codes, are_excluded) = codes(scope.categories);
    let rows: Vec<(String, String, i64)> = db::query!(
        "SELECT supplier_document, supplier_name, used_cents
         FROM expenses
         WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
           AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
           AND (category_code IN ({...codes})) <> {are_excluded}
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
        .map(|((code, _), (name, used_cents))| {
            let supplier = Supplier {
                name: name.into(),
                url: None,
                document: supplier::readable(code),
                used_cents,
            };

            (code, supplier)
        })
        .collect();
    suppliers.sort_by(|(_, left), (_, right)| {
        right
            .used_cents
            .cmp(&left.used_cents)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.document.cmp(&right.document))
    });
    suppliers.truncate(count);
    let links = SupplierLinks::find(scope, suppliers.iter().map(|(code, _)| *code)).await?;

    Ok(suppliers
        .into_iter()
        .map(|(code, supplier)| Supplier {
            url: links.url(code),
            ..supplier
        })
        .collect())
}

/// The addresses of the suppliers that have a page.
struct SupplierLinks {
    codes: HashSet<String>,
    period: Period,
}

impl SupplierLinks {
    async fn find(scope: ExpenseScope<'_>, documents: impl Iterator<Item = &str>) -> laravel::Result<Self> {
        let codes: HashSet<&str> = documents.collect();
        let codes: Vec<String> = codes.into_iter().map(Into::into).collect();
        let snapshot_id = scope.snapshot_id;
        let found: Vec<(String,)> = if codes.is_empty() {
            Vec::new()
        } else {
            db::query!("SELECT cnpj FROM suppliers WHERE snapshot_id = {snapshot_id} AND cnpj IN ({...codes})")
                .select_as()
                .await?
        };

        Ok(Self {
            codes: found.into_iter().map(|(code,)| code).collect(),
            period: scope.period,
        })
    }

    fn url(&self, document: &str) -> Option<String> {
        self.codes
            .contains(document)
            .then(|| format!("{}?periodo={}", super::supplier::path(document), self.period))
    }
}

/// The Chamber's codes of some categories, and whether they are the ones to leave out. The last
/// category has every code without another one, even those the Chamber still has to create.
fn codes(categories: Option<&[Category]>) -> (Vec<i32>, bool) {
    let assigned = |wanted: &dyn Fn(Category) -> bool| {
        ASSIGNED_CODES
            .iter()
            .filter(|(_, category)| wanted(*category))
            .map(|(code, _)| *code)
            .collect()
    };

    match categories {
        // Leaves out a code that doesn't exist, because the list can't be empty...
        None => (vec![i32::MIN], true),
        Some(wanted) if wanted.contains(&Category::Other) => (assigned(&|category| !wanted.contains(&category)), true),
        Some(wanted) => (assigned(&|category| wanted.contains(&category)), false),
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
