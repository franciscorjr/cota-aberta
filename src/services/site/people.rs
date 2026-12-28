//! Who was a deputy in a period, and what each one used in its settled months.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use cota_core::category::Category;
use cota_core::period::Date;
use cota_core::ranking::PeriodUse;
use cota_core::timeline::{Month, Period, Span};
use laravel::prelude::*;
use laravel::time::civil;
use laravel::{cache, db};
use serde::{Deserialize, Serialize};

use super::filters::{ExpenseFilter, span_parameters, url_with};
use super::stored;
use super::version::Version;
use crate::services::periods;
use crate::services::registry::content::date;

/// A deputy in office in a period, with the sums of its settled months.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: i32,
    pub name: String,
    pub state: String,
    pub party: String,
    /// The period the deputy's own page opens in.
    pub default_period: String,
    pub exercise_days: i64,
    pub month_units: i64,
    pub base_quota_cents: i64,
    pub used_cents: i64,
    /// In the order of [`Category::ALL`].
    pub category_cents: [i64; Category::ALL.len()],
}

impl Person {
    /// The deputy's numbers, counting only some kinds of expense when there is a filter.
    pub fn period_use(&self, categories: Option<&[Category]>) -> PeriodUse {
        PeriodUse {
            deputy_id: self.id,
            exercise_days: self.exercise_days,
            month_units: self.month_units,
            base_quota_cents: self.base_quota_cents,
            used_cents: categories.map_or(self.used_cents, |categories| used_in(categories, &self.category_cents)),
        }
    }

    pub fn path(&self) -> String {
        path(self.id, &self.name)
    }

    /// The deputy's page in this period, which the URL only names when it isn't the default one.
    pub fn url(&self, period: Period) -> String {
        let period = period.to_string();
        if period == self.default_period {
            self.path()
        } else {
            format!("{}?periodo={period}", self.path())
        }
    }

    /// The deputy's expenses in these months, which add up to the number of the ranking. The address
    /// always has the months, so it goes on showing them.
    pub fn expenses_url(&self, span: Span, expense: Option<ExpenseFilter>) -> String {
        expenses_url(&self.path(), span, expense, 1)
    }
}

/// The sum of some categories, given all of them in the order of [`Category::ALL`].
pub fn used_in(categories: &[Category], category_cents: &[i64; Category::ALL.len()]) -> i64 {
    categories
        .iter()
        .map(|category| category_cents[*category as usize])
        .sum()
}

/// Anyone who has been in office since the first legislature of the site, with the newest state and party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub id: i32,
    pub name: String,
    pub state: String,
    pub party: String,
}

impl Listed {
    pub fn path(&self) -> String {
        path(self.id, &self.name)
    }
}

/// The words of a name to search for, compared without accents, capitals or punctuation.
pub struct NameSearch(String);

impl NameSearch {
    pub fn new(name: &str) -> Self {
        Self(plain(name))
    }

    /// Whether every word is somewhere in the name, in any order.
    pub fn matches(&self, name: &str) -> bool {
        let name = plain(name);

        self.0.split('-').all(|word| name.contains(word))
    }
}

/// The only address of a deputy's page.
pub fn path(id: i32, name: &str) -> String {
    format!("/deputados/{id}-{}", plain(name))
}

pub fn expenses_url(path: &str, span: Span, expense: Option<ExpenseFilter>, page: usize) -> String {
    let [period, from, to] = span_parameters(span);
    let expense = expense.map(|expense| expense.in_expenses().code.to_owned());
    let page = (page > 1).then(|| page.to_string());

    url_with(
        &format!("{path}/despesas"),
        [period, from, to, ("despesa", expense), ("pagina", page)],
    )
}

/// A name without accents, capitals or punctuation, for addresses and for alphabetical order.
pub fn plain(name: &str) -> String {
    name.ascii().slug()
}

/// What the Chamber writes for who has no party.
pub const NO_PARTY: &str = "S.PART.";

pub fn party_name(party: &str) -> &str {
    if party == NO_PARTY { "Sem partido" } else { party }
}

pub const LIFETIME: Duration = Duration::from_secs(3 * 24 * 60 * 60);

/// Everyone in office in the settled months of a period or a range. Nobody, if it has none. There are
/// too many ranges to store them.
pub async fn in_office(version: &Version, span: impl Into<Span>) -> laravel::Result<Vec<Person>> {
    match span.into() {
        Span::Period(period) => {
            stored::remember(&key(version, period), LIFETIME, async || {
                find(version, period.into()).await
            })
            .await
        }
        range @ Span::Months(..) => find(version, range).await,
    }
}

/// The parties of everyone in the last legislature with settled months.
pub async fn parties(version: &Version) -> laravel::Result<BTreeSet<String>> {
    let legislature = Period::Legislature(version.timeline().default_period().legislature());

    Ok(in_office(version, legislature)
        .await?
        .into_iter()
        .map(|person| person.party)
        .collect())
}

/// Who was only in office in the months of a period that aren't settled yet, so without any day that
/// counts.
pub async fn newcomers(version: &Version, span: impl Into<Span>) -> laravel::Result<Vec<Person>> {
    let span = span.into();
    if version.timeline().is_closed(span) {
        return Ok(Vec::new());
    }

    match span {
        Span::Period(period) => {
            let key = format!("v{}:newcomers:{period}", version.snapshot_id);

            stored::remember(&key, LIFETIME, async || find_newcomers(version, span).await).await
        }
        Span::Months(..) => find_newcomers(version, span).await,
    }
}

async fn find_newcomers(version: &Version, span: Span) -> laravel::Result<Vec<Person>> {
    let timeline = version.timeline();
    let (first, last) = timeline.started(span);
    let settled = match timeline.settled(span) {
        Some((first, last)) => periods::deputies(&periods::uses(version.snapshot_id, first, last).await?),
        None => BTreeSet::new(),
    };
    let uses = periods::uses(version.snapshot_id, first, last)
        .await?
        .into_iter()
        .filter(|person| person.is_deputy() && !settled.contains(&person.deputy_id))
        .collect();
    let mut people = with_registry(version, span, last, uses, &HashMap::new()).await?;
    for person in &mut people {
        (person.exercise_days, person.month_units) = (0, 0);
        (person.base_quota_cents, person.used_cents) = (0, 0);
    }

    Ok(people)
}

/// Everyone that can be searched for, even who isn't in any ranking.
pub async fn everyone(version: &Version) -> laravel::Result<Vec<Listed>> {
    stored::remember(&everyone_key(version), LIFETIME, async || find_everyone(version).await).await
}

fn everyone_key(version: &Version) -> String {
    format!("v{}:everyone", version.snapshot_id)
}

async fn find_everyone(version: &Version) -> laravel::Result<Vec<Listed>> {
    let registry_import_id = version.registry_import_id;
    let states: Vec<(i32, String)> = db::query!(
        "SELECT DISTINCT ON (deputy_id) deputy_id, state FROM deputy_terms
         WHERE registry_import_id = {registry_import_id} ORDER BY deputy_id, first_day DESC"
    )
    .select_as()
    .await?;
    let mut names = names(registry_import_id).await?;
    let in_office = default_periods(version).await?;
    // From the oldest to the newest, so the newest is the one that stays...
    let mut parties: HashMap<i32, String> = party_rows(registry_import_id)
        .await?
        .into_iter()
        .map(|(deputy_id, party, _)| (deputy_id, party))
        .collect();

    states
        .into_iter()
        .filter(|(id, _)| in_office.contains_key(id))
        .map(|(id, state)| {
            let incomplete = || laravel::Error::msg(format!("deputy {id} is not complete in the registry"));

            Ok(Listed {
                id,
                name: names.remove(&id).ok_or_else(incomplete)?,
                state,
                party: parties.remove(&id).ok_or_else(incomplete)?,
            })
        })
        .collect()
}

/// Stores the list of the search and the periods of the current legislature before anyone asks for them.
pub async fn warm(version: &Version) -> laravel::Result<()> {
    cache::put(&everyone_key(version), find_everyone(version).await?, LIFETIME).await?;
    let timeline = version.timeline();
    let Some(legislature) = timeline.legislatures().pop() else {
        return Ok(());
    };
    for period in [Period::Legislature(legislature)]
        .into_iter()
        .chain(timeline.years(legislature))
    {
        cache::put(&key(version, period), find(version, period.into()).await?, LIFETIME).await?;
    }

    Ok(())
}

fn key(version: &Version, period: Period) -> String {
    format!("v{}:uses:{period}", version.snapshot_id)
}

/// What someone the Chamber stopped listing used in the settled months after the last check with them.
/// There are no days in office to compare it with.
#[derive(Clone, Debug)]
pub struct Unlisted {
    pub id: i32,
    pub last_listed_on: civil::Date,
    pub used_cents: i64,
    /// In the order of [`Category::ALL`].
    pub category_cents: [i64; Category::ALL.len()],
}

/// Everyone who wasn't listed anymore when a period or a range ended. Almost always, nobody.
pub async fn unlisted(version: &Version, span: impl Into<Span>) -> laravel::Result<Vec<Unlisted>> {
    let Some((first, last)) = version.timeline().settled(span) else {
        return Ok(Vec::new());
    };
    let registry_import_id = version.registry_import_id;
    let rows: Vec<(i32, civil::Date)> = db::query!(
        "SELECT deputy_id, last_listed_on FROM deputies
         WHERE registry_import_id = {registry_import_id} AND last_listed_on IS NOT NULL ORDER BY deputy_id"
    )
    .select_as()
    .await?;

    let mut unlisted = Vec::new();
    for (id, last_listed_on) in rows {
        let day = date(last_listed_on);
        let next = Date::last_of_month(day.year, day.month).next();
        let from = first.max((next.year, next.month));
        if from > last {
            continue;
        }
        let category_cents = categories(version.snapshot_id, from, last)
            .await?
            .remove(&id)
            .unwrap_or_default();
        unlisted.push(Unlisted {
            id,
            last_listed_on,
            used_cents: category_cents.iter().sum(),
            category_cents,
        });
    }

    Ok(unlisted)
}

async fn find(version: &Version, span: Span) -> laravel::Result<Vec<Person>> {
    let Some((first, last)) = version.timeline().settled(span) else {
        return Ok(Vec::new());
    };
    let uses = periods::uses(version.snapshot_id, first, last).await?;
    let mut uses: Vec<_> = uses.into_iter().filter(PeriodUse::is_deputy).collect();
    let mut categories = categories(version.snapshot_id, first, last).await?;
    for later in unlisted(version, span).await? {
        if let Some(person) = uses.iter_mut().find(|person| person.deputy_id == later.id) {
            person.used_cents -= later.used_cents;
        }
        if let Some(category_cents) = categories.get_mut(&later.id) {
            for (cents, later) in category_cents.iter_mut().zip(later.category_cents) {
                *cents -= later;
            }
        }
    }

    with_registry(version, span, last, uses, &categories).await
}

/// Adds the names, the states and the parties to what each person used until the last month.
async fn with_registry(
    version: &Version,
    span: Span,
    last: Month,
    uses: Vec<PeriodUse>,
    categories: &HashMap<i32, [i64; 7]>,
) -> laravel::Result<Vec<Person>> {
    let mandates = mandates(version.registry_import_id, span.legislature(), last).await?;
    let mut names = names(version.registry_import_id).await?;
    let defaults = default_periods(version).await?;

    uses.into_iter()
        .map(|person| {
            let id = person.deputy_id;
            let incomplete = || laravel::Error::msg(format!("deputy {id} is not complete in the registry"));
            let (state, party) = mandates.get(&id).cloned().ok_or_else(incomplete)?;

            Ok(Person {
                id,
                name: names.remove(&id).ok_or_else(incomplete)?,
                state,
                party,
                default_period: defaults.get(&id).ok_or_else(incomplete)?.to_string(),
                exercise_days: person.exercise_days,
                month_units: person.month_units,
                base_quota_cents: person.base_quota_cents,
                used_cents: person.used_cents,
                category_cents: categories.get(&id).copied().unwrap_or_default(),
            })
        })
        .collect()
}

async fn names(registry_import_id: i64) -> laravel::Result<HashMap<i32, String>> {
    let names: Vec<(i32, String)> =
        db::query!("SELECT deputy_id, name FROM deputies WHERE registry_import_id = {registry_import_id}")
            .select_as()
            .await?;

    Ok(names.into_iter().collect())
}

async fn categories(snapshot_id: i64, first: Month, last: Month) -> laravel::Result<HashMap<i32, [i64; 7]>> {
    let mut categories: HashMap<i32, [i64; 7]> = HashMap::new();
    for (deputy_id, code, used_cents) in periods::categories(snapshot_id, first, last).await? {
        let category =
            Category::from_code(&code).ok_or_else(|| laravel::Error::msg(format!("unknown category {code}")))?;
        categories.entry(deputy_id).or_default()[category as usize] = used_cents;
    }

    Ok(categories)
}

/// The state of each deputy in the legislature, and the party on the last day in office until the end
/// of a month.
async fn mandates(
    registry_import_id: i64,
    legislature: i32,
    last: Month,
) -> laravel::Result<HashMap<i32, (String, String)>> {
    let terms: Vec<(i32, String, civil::Date, Option<civil::Date>)> = db::query!(
        "SELECT deputy_id, state, first_day, last_day FROM deputy_terms
         WHERE registry_import_id = {registry_import_id} AND legislature = {legislature}"
    )
    .select_as()
    .await?;
    let end = Date::last_of_month(last.0, last.1);
    let mut last_days: BTreeMap<i32, (String, Date)> = BTreeMap::new();
    for (deputy_id, state, first_day, last_day) in terms {
        if date(first_day) > end {
            continue;
        }
        let last_day = last_day.map_or(end, |day| date(day).min(end));
        let entry = last_days.entry(deputy_id).or_insert((state, last_day));
        entry.1 = entry.1.max(last_day);
    }

    let mut parties: HashMap<i32, Vec<(String, Date)>> = HashMap::new();
    for (deputy_id, party, first_day) in party_rows(registry_import_id).await? {
        parties.entry(deputy_id).or_default().push((party, date(first_day)));
    }

    Ok(last_days
        .into_iter()
        .filter_map(|(deputy_id, (state, day))| {
            let party = parties
                .get(&deputy_id)?
                .iter()
                .rev()
                .find(|(_, first_day)| *first_day <= day)?
                .0
                .clone();

            Some((deputy_id, (state, party)))
        })
        .collect())
}

/// The parties of each deputy, from the oldest to the newest.
async fn party_rows(registry_import_id: i64) -> laravel::Result<Vec<(i32, String, civil::Date)>> {
    db::query!(
        "SELECT deputy_id, party, first_day FROM deputy_parties
         WHERE registry_import_id = {registry_import_id} ORDER BY deputy_id, first_day"
    )
    .select_as()
    .await
}

async fn default_periods(version: &Version) -> laravel::Result<HashMap<i32, Period>> {
    let snapshot_id = version.snapshot_id;
    let rows: Vec<(i32, i16, i16)> = db::query!(
        "SELECT deputy_id, year, month FROM deputy_months
         WHERE snapshot_id = {snapshot_id} AND exercise_days > 0"
    )
    .select_as()
    .await?;
    let mut months: HashMap<i32, Vec<Month>> = HashMap::new();
    for (deputy_id, year, month) in rows {
        months
            .entry(deputy_id)
            .or_default()
            .push((i32::from(year), month as u8));
    }
    let timeline = version.timeline();

    Ok(months
        .into_iter()
        .filter_map(|(deputy_id, months)| Some((deputy_id, timeline.default_period_of(&months)?)))
        .collect())
}
