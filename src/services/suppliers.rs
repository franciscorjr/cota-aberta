//! Calculates what each company received in a version, by CNPJ.

use std::collections::HashMap;

use cota_core::period::{Date, legislature, legislature_days};
use cota_core::supplier::Document;
use laravel::db::{self, AssertSqlSafe, values};
use laravel::time::tz::TimeZone;
use serde_json::json;

use super::calculation::{BLOCK_ROWS, category_sql};
use super::ingestion::snapshots::Version;
use super::registry::content::date;
use super::registry::parts::FIRST_LEGISLATURE;
use super::site::people::plain;

/// How many of the other names of a supplier are kept.
const MAX_OTHER_NAMES: usize = 10;

/// A way the name of a supplier was written.
#[derive(Debug, db::FromRow)]
struct Spelling {
    document: String,
    name: String,
    entries: i64,
}

#[derive(Debug, PartialEq, Eq)]
struct Names {
    name: String,
    others: Vec<String>,
    other_count: usize,
}

/// Fills the supplier tables of a version whose imports are already recorded. Only companies enter,
/// and only what deputies of the month's legislature paid. The caller's transaction undoes everything
/// if it fails.
pub async fn calculate(
    snapshot_id: i64,
    registry_import_id: i64,
    settled_until: Option<Date>,
    today: Date,
) -> laravel::Result<()> {
    let expenses = expenses_sql(snapshot_id, registry_import_id, today);
    analyze("deputy_terms").await?;
    store_suppliers(snapshot_id, &expenses).await?;
    analyze("suppliers").await?;
    let Some(last) = settled_until else {
        return Ok(());
    };

    // Built only from numbers and constants. Inserting in the order of the key keeps its index small...
    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "INSERT INTO supplier_totals
                 (snapshot_id, cnpj, legislature, year, deputy_id, category, used_cents, entry_count)
             SELECT {snapshot_id}, suppliers.cnpj, legislature, year, expenses.deputy_id, {category} AS category,
                    sum(used_cents), count(*)
             FROM {expenses}
             JOIN suppliers ON suppliers.snapshot_id = {snapshot_id} AND suppliers.cnpj = supplier_document
             WHERE (year, month) <= ({last_year}, {last_month})
             GROUP BY suppliers.cnpj, legislature, year, expenses.deputy_id, 6
             ORDER BY 2, 3, 4, 5, 6",
            category = category_sql(),
            last_year = last.year,
            last_month = last.month,
        )))
        .insert()
        .await?;

    Ok(())
}

/// Tells the database about the rows that were just inserted. Without it, it expects none of them, and
/// the joins of a version with a new registry take almost an hour instead of a second.
async fn analyze(table: &'static str) -> laravel::Result<()> {
    db::default_connection()?
        .query(AssertSqlSafe(format!("ANALYZE {table}")))
        .statement()
        .await?;

    Ok(())
}

/// What a company received in a period.
#[derive(Clone, Debug, PartialEq, Eq, db::FromRow)]
pub struct Received {
    pub cnpj: String,
    pub used_cents: i64,
    pub deputy_count: i64,
    pub entry_count: i64,
}

/// What each company received in these years, until a month. The stored totals of the last year may
/// have newer months, which are taken out so that an old reference can still be compared.
pub async fn received(version: &Version, years: (i32, i32), last: (i32, u8)) -> laravel::Result<Vec<Received>> {
    let (Some(registry_import_id), Some(settled_until)) = (version.registry_import_id, version.settled_until) else {
        return Ok(Vec::new());
    };
    let published_on = date(version.published_at.to_zoned_datetime(TimeZone::UTC).date());

    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT cnpj, sum(cents)::bigint AS used_cents, count(*) AS deputy_count, sum(entries)::bigint AS entry_count
             FROM (SELECT cnpj, deputy_id, sum(cents) AS cents, sum(entries) AS entries
                   FROM (SELECT cnpj, deputy_id, used_cents AS cents, entry_count AS entries
                         FROM supplier_totals
                         WHERE snapshot_id = {version} AND year BETWEEN {first} AND {last_year}
                         UNION ALL
                         SELECT supplier_document, expenses.deputy_id, -used_cents, -1
                         FROM {expenses}
                         JOIN suppliers ON suppliers.snapshot_id = {version} AND suppliers.cnpj = supplier_document
                         WHERE year BETWEEN {first} AND {last_year} AND (year, month) > ({until_year}, {until_month})
                           AND (year, month) <= ({settled_year}, {settled_month})) entries
                   GROUP BY 1, 2
                   HAVING sum(entries) > 0) deputies
             GROUP BY 1",
            version = version.id,
            expenses = expenses_sql(version.id, registry_import_id, published_on),
            first = years.0,
            last_year = years.1,
            until_year = last.0,
            until_month = last.1,
            settled_year = settled_until.year(),
            settled_month = settled_until.month(),
        )))
        .select_as()
        .await
}

/// The expenses of a version that were paid by someone with a mandate in the month's legislature.
fn expenses_sql(snapshot_id: i64, registry_import_id: i64, today: Date) -> String {
    let legislatures: Vec<_> = (FIRST_LEGISLATURE..=legislature(today.year, today.month))
        .map(|number| {
            let (first, last) = legislature_days(number);

            format!(
                "({number}, {}, {}, {}, {})",
                first.year, first.month, last.year, last.month
            )
        })
        .collect();

    format!(
        "expenses
         JOIN (VALUES {}) periods (legislature, first_year, first_month, last_year, last_month)
           ON (year, month) BETWEEN (first_year, first_month) AND (last_year, last_month)
          AND import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
         JOIN (SELECT DISTINCT deputy_id, legislature AS of_legislature FROM deputy_terms
               WHERE registry_import_id = {registry_import_id}) mandates
           ON mandates.deputy_id = expenses.deputy_id AND of_legislature = legislature",
        legislatures.join(", ")
    )
}

async fn store_suppliers(snapshot_id: i64, expenses: &str) -> laravel::Result<()> {
    // The names of each document come from the newest to the oldest...
    let spellings: Vec<Spelling> = db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT supplier_document AS document, btrim(supplier_name) AS name, count(*) AS entries
             FROM {expenses}
             GROUP BY 1, 2
             ORDER BY 1, max(ROW(year, month, coalesce(issued_at, '-infinity'), -import_id, -row_number)) DESC"
        )))
        .select_as()
        .await?;

    let mut rows = Vec::with_capacity(BLOCK_ROWS);
    for spellings in spellings.chunk_by(|left, right| left.document == right.document) {
        let cnpj = &spellings[0].document;
        if !Document::of(cnpj).identifies() {
            continue;
        }
        let names = names(spellings);
        rows.push(values! {
            snapshot_id: snapshot_id,
            cnpj: cnpj.clone(),
            name: names.name,
            other_names: json!(names.others),
            other_name_count: names.other_count as i32,
        });
        if rows.len() == BLOCK_ROWS {
            db::table("suppliers").insert(std::mem::take(&mut rows)).await?;
        }
    }
    if !rows.is_empty() {
        db::table("suppliers").insert(rows).await?;
    }

    Ok(())
}

/// Chooses the newest name, and joins the other ones that only differ in accents, capitals or
/// punctuation. Each one is shown as it was written most often.
fn names(spellings: &[Spelling]) -> Names {
    let name = spellings
        .iter()
        .map(|spelling| &spelling.name)
        .find(|name| !name.is_empty())
        .cloned()
        .unwrap_or_default();

    let mut others: Vec<(&Spelling, i64)> = Vec::new();
    let mut indexes: HashMap<String, usize> = HashMap::new();
    let current = plain(&name);
    for spelling in spellings {
        let key = plain(&spelling.name);
        if key.is_empty() || key == current {
            continue;
        }
        let index = *indexes.entry(key).or_insert_with(|| {
            others.push((spelling, 0));
            others.len() - 1
        });
        let (shown, entries) = &mut others[index];
        *entries += spelling.entries;
        if spelling.entries > shown.entries {
            *shown = spelling;
        }
    }
    others.sort_by(|(left, left_entries), (right, right_entries)| {
        right_entries.cmp(left_entries).then_with(|| left.name.cmp(&right.name))
    });

    Names {
        name,
        other_count: others.len(),
        others: others
            .into_iter()
            .take(MAX_OTHER_NAMES)
            .map(|(spelling, _)| spelling.name.clone())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(spellings: &[(&str, i64)]) -> Names {
        let spellings: Vec<_> = spellings
            .iter()
            .map(|(name, entries)| Spelling {
                document: "11222333000181".into(),
                name: (*name).into(),
                entries: *entries,
            })
            .collect();

        names(&spellings)
    }

    #[test]
    fn the_newest_name_is_shown_and_the_others_are_joined() {
        let names = found(&[
            ("Loja Nova Ltda.", 1),
            ("LOJA NOVA  LTDA", 9),
            ("LOJA ANTIGA", 2),
            ("Padaria Inventada", 4),
            ("Lója Antiga!", 3),
            ("", 50),
        ]);

        assert_eq!(names.name, "Loja Nova Ltda.");
        assert_eq!(names.others, ["Lója Antiga!", "Padaria Inventada"]);
        assert_eq!(names.other_count, 2);
    }

    #[test]
    fn only_ten_other_names_are_kept() {
        let names_of: Vec<_> = (1..=13).map(|number| format!("LOJA {number:02}")).collect();
        let spellings: Vec<_> = names_of.iter().map(String::as_str).zip(1..).collect();

        let names = found(&spellings);

        assert_eq!((names.name.as_str(), names.other_count), ("LOJA 01", 12));
        assert_eq!(names.others.len(), 10);
        assert_eq!(names.others[0], "LOJA 13");
    }

    #[test]
    fn a_name_that_is_missing_is_never_invented() {
        assert_eq!(found(&[("", 2), ("LOJA", 1)]).name, "LOJA");
        assert_eq!(found(&[("", 2)]).name, "");
    }
}
