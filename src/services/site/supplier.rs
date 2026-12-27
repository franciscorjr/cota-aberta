//! What a company received, always by CNPJ.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use cota_core::category::Category;

use cota_core::ranking::share_tenths;
use cota_core::supplier::{Document, readable};
use cota_core::timeline::{Period, Timeline};
use laravel::db;
use laravel::time::civil::{self, DateTime};
use serde::{Deserialize, Serialize};

use super::choices::{Choice, PeriodChoices};
use super::expenses::{invoice_url, is_withheld, kind};
use super::filters::url_with;
use super::people::{self, Listed, Person, plain};
use super::profile::category_label;
use super::version::Version;
use super::{states, stored};

pub const PER_PAGE: usize = 50;
const RECENT_PAYMENTS: i64 = 10;

/// A company with a page, which is any that a deputy has paid.
#[derive(Debug, db::FromRow)]
pub struct Supplier {
    pub cnpj: String,
    pub name: String,
    #[db(json)]
    pub other_names: Vec<String>,
    pub other_name_count: i32,
}

/// What a deputy paid to the company in a year, in settled months.
#[derive(Debug, db::FromRow)]
struct Total {
    legislature: i32,
    year: i16,
    deputy_id: i32,
    category: String,
    used_cents: i64,
}

/// Reads a CNPJ from an address, with or without punctuation. Other documents have no page.
pub fn read_cnpj(text: &str) -> Option<String> {
    let cnpj: String = text
        .chars()
        .filter(|char| !matches!(char, '.' | '/' | '-' | ' '))
        .map(|char| char.to_ascii_uppercase())
        .collect();
    let is_valid = cnpj.len() == 14 && cnpj.bytes().all(|byte| byte.is_ascii_alphanumeric());

    (is_valid && Document::of(&cnpj).identifies()).then_some(cnpj)
}

pub async fn find(version: &Version, cnpj: &str) -> laravel::Result<Option<Supplier>> {
    let snapshot_id = version.snapshot_id;

    db::query!(
        "SELECT cnpj, name, other_names, other_name_count FROM suppliers
         WHERE snapshot_id = {snapshot_id} AND cnpj = {cnpj}"
    )
    .select_one_as()
    .await
}

/// The fewest deputies who must have paid a company, in the same legislature, for its name to be
/// searched for.
pub const MIN_DEPUTIES: i64 = 20;

/// A company known by enough deputies to be found by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::FromRow)]
pub struct Searchable {
    pub cnpj: String,
    pub name: String,
    /// The most deputies who paid it in a legislature, and the newest legislature that qualifies.
    pub deputies: i64,
    pub legislature: i32,
}

/// The companies that at least [`MIN_DEPUTIES`] deputies paid in the settled months of a legislature.
/// A name with a CPF, even a masked one, belongs to a person, so only the CNPJ finds it.
pub async fn searchable(version: &Version) -> laravel::Result<Vec<Searchable>> {
    let snapshot_id = version.snapshot_id;
    let key = format!("v{snapshot_id}:searchable-suppliers");

    stored::remember(&key, people::LIFETIME, async || {
        db::query!(
            "SELECT suppliers.cnpj, name, max(deputies) AS deputies, max(legislature) AS legislature
             FROM (SELECT cnpj, legislature, count(DISTINCT deputy_id) AS deputies FROM supplier_totals
                   WHERE snapshot_id = {snapshot_id}
                   GROUP BY cnpj, legislature HAVING count(DISTINCT deputy_id) >= {MIN_DEPUTIES}) paid
             JOIN suppliers ON suppliers.snapshot_id = {snapshot_id} AND suppliers.cnpj = paid.cnpj
             WHERE name <> '' AND position('***' IN name) = 0
             GROUP BY suppliers.cnpj, name
             ORDER BY suppliers.cnpj"
        )
        .select_as()
        .await
    })
    .await
}

pub fn path(cnpj: &str) -> String {
    format!("/fornecedores/{cnpj}")
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPage {
    pub name: String,
    pub cnpj: Option<String>,
    pub other_names: Vec<String>,
    pub other_name_count: i32,
    pub period: PeriodChoices,
    /// Of the settled months. Missing when nothing was received in them.
    pub received: Option<Received>,
    pub payers: Vec<Payer>,
    pub page: usize,
    pub pages: usize,
    pub previous_url: Option<String>,
    pub next_url: Option<String>,
    pub years: Vec<Year>,
    pub payments: Vec<Payment>,
    /// Where a company that received nothing in the period did receive.
    pub periods_received: Vec<Choice>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub used_cents: i64,
    pub deputies: usize,
    /// The kind of expense, when there is only one.
    pub only_category: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payer {
    #[serde(skip)]
    pub id: i32,
    pub name: String,
    pub url: String,
    /// The deputy's expenses with the supplier in the period.
    pub expenses_url: String,
    pub party: String,
    pub state: &'static str,
    pub used_cents: i64,
    /// Missing when the total isn't positive.
    pub share: Option<i64>,
}

/// The settled months of a year of the legislature.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Year {
    pub year: i32,
    pub first_month: u8,
    pub last_month: u8,
    pub used_cents: i64,
    /// The part of the year with the largest amount.
    pub bar: Option<i64>,
    pub is_chosen: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub deputy: String,
    pub deputy_url: String,
    pub kind: String,
    pub issued_on: Option<civil::Date>,
    pub used_cents: i64,
    pub invoice_url: Option<String>,
    pub is_withheld: bool,
    pub is_partial: bool,
}

#[derive(db::FromRow)]
struct PaymentRow {
    deputy_id: i32,
    category_code: i32,
    category_name: String,
    year: i16,
    month: i16,
    issued_at: Option<DateTime>,
    used_cents: i64,
    source_url: Option<String>,
}

impl Supplier {
    /// The address in a period, which is only named when it isn't the default one.
    pub fn url(&self, period: Period, default: Period, page: usize) -> String {
        url_with(
            &path(&self.cnpj),
            [
                ("periodo", (period != default).then(|| period.to_string())),
                ("pagina", (page > 1).then(|| page.to_string())),
            ],
        )
    }

    /// The newest legislature in which the company received, even in months that aren't settled.
    pub async fn default_period(&self, version: &Version) -> laravel::Result<Period> {
        let timeline = version.timeline();
        let mut newest = None;
        for number in timeline.legislatures().into_iter().rev().map(Period::Legislature) {
            if !self.payments(version, number, 1).await?.is_empty() {
                newest = Some(number);
                break;
            }
        }

        Ok(newest.unwrap_or(timeline.default_period()))
    }

    /// Everything received in settled months.
    async fn totals(&self, version: &Version) -> laravel::Result<Vec<Total>> {
        let (snapshot_id, cnpj) = (version.snapshot_id, &self.cnpj);

        db::query!(
            "SELECT legislature, year, deputy_id, category, used_cents FROM supplier_totals
             WHERE snapshot_id = {snapshot_id} AND cnpj = {cnpj}"
        )
        .select_as()
        .await
    }

    /// The newest payments of a period, settled or not, by who had a mandate in its legislature.
    async fn payments(&self, version: &Version, period: Period, limit: i64) -> laravel::Result<Vec<PaymentRow>> {
        let (snapshot_id, registry_import_id, cnpj) = (version.snapshot_id, version.registry_import_id, &self.cnpj);
        let ((first_year, first_month), (last_year, last_month)) = version.timeline().started(period);
        let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
        let legislature = period.legislature();

        db::query!(
            "SELECT deputy_id, category_code, category_name, year, month, issued_at, used_cents, source_url
             FROM expenses
             WHERE import_id IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id})
               AND supplier_document = {cnpj}
               AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
               AND EXISTS (SELECT 1 FROM deputy_terms
                           WHERE registry_import_id = {registry_import_id} AND legislature = {legislature}
                             AND deputy_terms.deputy_id = expenses.deputy_id)
             ORDER BY year DESC, month DESC, issued_at DESC NULLS LAST, import_id, row_number
             LIMIT {limit}"
        )
        .select_as()
        .await
    }

    /// The years with something received, and the January that ends a legislature by its legislature.
    async fn periods_received(&self, version: &Version, totals: &[Total]) -> laravel::Result<BTreeSet<Period>> {
        let timeline = version.timeline();
        let mut periods: BTreeSet<Period> = totals
            .iter()
            .map(|total| {
                let year = Period::Year(i32::from(total.year));

                if year.legislature() == total.legislature {
                    year
                } else {
                    Period::Legislature(total.legislature)
                }
            })
            .collect();
        // Only the last months may have something that isn't in the totals...
        for number in timeline.legislatures() {
            for period in timeline.years(number) {
                if !timeline.is_closed(period)
                    && !periods.contains(&period)
                    && !self.payments(version, period, 1).await?.is_empty()
                {
                    periods.insert(period);
                }
            }
        }

        Ok(periods)
    }
}

/// Finds the names, the parties and the states of the deputies of a period.
struct Deputies {
    in_office: HashMap<i32, Person>,
    everyone: HashMap<i32, Listed>,
    period: Period,
}

impl Deputies {
    async fn find(version: &Version, period: Period) -> laravel::Result<Self> {
        Ok(Self {
            in_office: people::in_office(version, period)
                .await?
                .into_iter()
                .map(|person| (person.id, person))
                .collect(),
            everyone: people::everyone(version)
                .await?
                .into_iter()
                .map(|deputy| (deputy.id, deputy))
                .collect(),
            period,
        })
    }

    fn name(&self, id: i32) -> laravel::Result<&str> {
        Ok(&self.listed(id)?.name)
    }

    /// The deputy's own page, in the same period.
    fn url(&self, id: i32) -> laravel::Result<String> {
        Ok(match self.in_office.get(&id) {
            Some(person) => person.url(self.period),
            None => format!("{}?periodo={}", self.listed(id)?.path(), self.period),
        })
    }

    /// The party at the end of the period, as in the ranking, or the last one of who wasn't in office.
    fn party_and_state(&self, id: i32) -> laravel::Result<(&str, &str)> {
        Ok(match self.in_office.get(&id) {
            Some(person) => (&person.party, &person.state),
            None => {
                let deputy = self.listed(id)?;

                (&deputy.party, &deputy.state)
            }
        })
    }

    fn listed(&self, id: i32) -> laravel::Result<&Listed> {
        self.everyone
            .get(&id)
            .ok_or_else(|| laravel::Error::msg(format!("deputy {id} is not complete in the registry")))
    }
}

pub async fn build(
    version: &Version,
    supplier: Supplier,
    (period, default): (Period, Period),
    page: usize,
) -> laravel::Result<SupplierPage> {
    let timeline = version.timeline();
    let totals = supplier.totals(version).await?;
    let deputies = Deputies::find(version, period).await?;
    let of_period: Vec<_> = totals
        .iter()
        .filter(|total| {
            total.legislature == period.legislature()
                && (!period.is_year() || period == Period::Year(i32::from(total.year)))
        })
        .collect();

    let received = received(&of_period);
    let payers = payers(&of_period, &deputies, &supplier.cnpj)?;
    let pages = payers.len().div_ceil(PER_PAGE).max(1);
    let page = if page > pages { 1 } else { page };
    let page_url = |page: usize| (1..=pages).contains(&page).then(|| supplier.url(period, default, page));
    let payments: Vec<_> = supplier
        .payments(version, period, RECENT_PAYMENTS)
        .await?
        .into_iter()
        .map(|row| payment(row, &deputies, &timeline))
        .collect::<laravel::Result<_>>()?;
    let periods_received = if of_period.is_empty() && payments.is_empty() {
        supplier.periods_received(version, &totals).await?
    } else {
        BTreeSet::new()
    };

    Ok(SupplierPage {
        cnpj: readable(&supplier.cnpj),
        period: PeriodChoices::new(&timeline, &timeline.legislatures(), period, |period| {
            supplier.url(period, default, 1)
        }),
        received,
        payers: payers.into_iter().skip((page - 1) * PER_PAGE).take(PER_PAGE).collect(),
        page,
        pages,
        previous_url: page_url(page - 1),
        next_url: page_url(page + 1),
        years: years(&totals, &timeline, period),
        payments,
        periods_received: periods_received
            .into_iter()
            .map(|period| {
                let choices = PeriodChoices::new(&timeline, &[], period, |_| String::new());

                Choice::new(choices.label, supplier.url(period, default, 1), false)
            })
            .collect(),
        name: supplier.name,
        other_names: supplier.other_names,
        other_name_count: supplier.other_name_count,
    })
}

fn received(totals: &[&Total]) -> Option<Received> {
    let categories: BTreeSet<&str> = totals.iter().map(|total| total.category.as_str()).collect();
    let deputies: BTreeSet<i32> = totals.iter().map(|total| total.deputy_id).collect();

    (!totals.is_empty()).then(|| Received {
        used_cents: totals.iter().map(|total| total.used_cents).sum(),
        deputies: deputies.len(),
        only_category: categories
            .first()
            .filter(|_| categories.len() == 1)
            .and_then(|code| Category::from_code(code))
            .map(category_label),
    })
}

/// From who paid the most to who paid the least.
fn payers(totals: &[&Total], deputies: &Deputies, cnpj: &str) -> laravel::Result<Vec<Payer>> {
    let mut by_deputy: BTreeMap<i32, i64> = BTreeMap::new();
    for total in totals {
        *by_deputy.entry(total.deputy_id).or_default() += total.used_cents;
    }
    let whole = by_deputy.values().sum();
    let mut payers: Vec<_> = by_deputy
        .into_iter()
        .map(|(id, used_cents)| {
            let (party, state) = deputies.party_and_state(id)?;

            Ok(Payer {
                id,
                name: deputies.name(id)?.into(),
                url: deputies.url(id)?,
                expenses_url: format!(
                    "{}/despesas?periodo={}&fornecedor={cnpj}",
                    deputies.listed(id)?.path(),
                    deputies.period
                ),
                party: party.into(),
                state: states::name(state).unwrap_or_default(),
                used_cents,
                share: share_tenths(used_cents, whole),
            })
        })
        .collect::<laravel::Result<_>>()?;
    payers.sort_by_cached_key(|payer| (std::cmp::Reverse(payer.used_cents), plain(&payer.name)));

    Ok(payers)
}

fn payment(row: PaymentRow, deputies: &Deputies, timeline: &Timeline) -> laravel::Result<Payment> {
    Ok(Payment {
        deputy: deputies.name(row.deputy_id)?.into(),
        deputy_url: deputies.url(row.deputy_id)?,
        kind: kind(&row.category_name),
        issued_on: row.issued_at.map(DateTime::date),
        used_cents: row.used_cents,
        is_withheld: is_withheld(row.category_code, row.source_url.as_deref()),
        invoice_url: invoice_url(row.source_url),
        is_partial: !timeline.is_settled((i32::from(row.year), row.month as u8)),
    })
}

/// Every year of the period's legislature with a settled month.
fn years(totals: &[Total], timeline: &Timeline, period: Period) -> Vec<Year> {
    let number = period.legislature();
    let Some((first, last)) = timeline.settled(Period::Legislature(number)) else {
        return Vec::new();
    };
    let mut years: Vec<Year> = (first.0..=last.0)
        .map(|year| Year {
            year,
            first_month: if year == first.0 { first.1 } else { 1 },
            last_month: if year == last.0 { last.1 } else { 12 },
            used_cents: totals
                .iter()
                .filter(|total| total.legislature == number && i32::from(total.year) == year)
                .map(|total| total.used_cents)
                .sum(),
            bar: None,
            is_chosen: !period.is_year() || period == Period::Year(year),
        })
        .collect();
    let largest = years.iter().map(|year| year.used_cents).max().unwrap_or_default();
    for year in &mut years {
        year.bar = share_tenths(year.used_cents, largest);
    }

    years
}
