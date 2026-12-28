//! Everything a deputy's page shows.

use cota_core::card::Card;
use cota_core::category::Category;
use cota_core::period::{Date, legislature, legislature_days};
use cota_core::ranking::{Direction, MIN_EXERCISE_DAYS, Measure, PeriodUse, rank, share_tenths};
use cota_core::role::{BodyType, Role};
use cota_core::timeline::{Month, Period, Span, Timeline};
use laravel::db;
use laravel::time::civil;
use serde::Serialize;

use super::choices::{Choice, PeriodChoices};
use super::comparison::Choices;
use super::expenses::{self, Expense, ExpenseScope, Supplier};
use super::filters::{DEPUTY_EXPENSES, ExpenseFilters, RankingFilters, month_code, span_parameters, url_with};
use super::sharing::Site;
use super::version::Version;
use super::{people, states};
use crate::services::registry::content::date;

const TOP_SUPPLIERS: usize = 5;
const RECENT_EXPENSES: usize = 4;

/// What the registry and the version know about a deputy, in every period.
pub struct Record {
    pub id: i32,
    pub name: String,
    pub photo_url: Option<String>,
    /// Only of who the Chamber stopped listing: the last check with the deputy.
    pub last_listed_on: Option<civil::Date>,
    terms: Vec<Term>,
    parties: Vec<Days>,
    months: Vec<DeputyMonth>,
}

struct Term {
    legislature: i32,
    state: String,
    first_day: civil::Date,
    last_day: Option<civil::Date>,
}

/// A stay in a party, or a time in office.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Days {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub first_day: civil::Date,
    pub last_day: Option<civil::Date>,
}

struct DeputyMonth {
    month: Month,
    totals: PeriodUse,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub party: String,
    pub state: &'static str,
    /// Such as `da Bahia`.
    pub of_state: &'static str,
    pub photo_url: Option<String>,
    pub initials: String,
    /// The times in office in the legislature, from the newest to the oldest.
    pub terms: Vec<Days>,
    pub period: PeriodChoices,
    pub status: Status,
    pub usage: Option<Usage>,
    /// Of the settled months. Missing when nothing was used in them, or there are none.
    pub used_cents: Option<i64>,
    /// Only of who the Chamber stopped listing.
    pub last_listed_on: Option<civil::Date>,
    /// The part of the total after that day, which isn't in the measures.
    pub later_cents: i64,
    pub ranking_url: String,
    pub compare_url: String,
    /// Only when the period has a card.
    pub sharing_url: Option<String>,
    pub roles: Vec<Days>,
    pub bars: Vec<Bar>,
    pub categories: Vec<CategoryUse>,
    pub suppliers: Vec<Supplier>,
    pub expenses: Vec<Expense>,
    pub expenses_url: String,
    /// The parties in the legislature, when there was more than one.
    pub parties: Vec<Days>,
    /// Where someone who wasn't in office in the period was.
    pub periods_in_office: Vec<Choice>,
    pub chamber_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// In office in settled months, so there is a share.
    Settled,
    /// In office only in months that aren't settled yet.
    Unsettled,
    /// Never in office in the period, which has expenses of older ones.
    Adjustments,
    Absent,
}

/// Why a period has no card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoCard {
    Unsettled,
    Adjustments,
    Absent,
    /// The credits were larger than the expenses.
    Credits,
}

/// The deputy's measures. The share is in tenths of a percentage point.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub share: i64,
    /// Whether the share, as shown, is above 100.0%.
    pub is_above_quota: bool,
    pub used_cents: i64,
    pub base_quota_cents: i64,
    pub average_cents: i64,
    pub exercise_days: i64,
    pub min_exercise_days: i64,
    /// Missing for who was in office for too few days.
    pub position: Option<usize>,
    pub compared: usize,
}

/// A month or, in a legislature, a year.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    pub year: i32,
    pub month: Option<u8>,
    pub settled_cents: i64,
    pub partial_cents: i64,
    /// Whether some of its months aren't settled.
    pub has_partial: bool,
    pub was_in_office: bool,
    /// Of the settled months.
    pub base_quota_cents: i64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryUse {
    pub label: &'static str,
    pub used_cents: i64,
    /// Missing when the total isn't positive.
    pub share: Option<i64>,
    /// The expenses that add up to it. Only a deputy has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

pub const fn category_label(category: Category) -> &'static str {
    match category {
        Category::Publicity => "Divulgação do mandato",
        Category::AirTravel => "Passagens aéreas",
        Category::OfficialMissionTravel => "Passagens aéreas de missão oficial",
        Category::VehicleRental => "Aluguel de veículos",
        Category::SupportOffice => "Escritório de apoio",
        Category::Fuel => "Combustíveis",
        Category::Other => "Outras despesas",
    }
}

impl Record {
    /// Finds who has been a deputy since the first legislature of the site.
    pub async fn find(version: &Version, id: i32) -> laravel::Result<Option<Self>> {
        let (registry_import_id, snapshot_id) = (version.registry_import_id, version.snapshot_id);
        let deputy: Option<(String, Option<String>, Option<civil::Date>)> = db::query!(
            "SELECT name, photo_url, last_listed_on FROM deputies
             WHERE registry_import_id = {registry_import_id} AND deputy_id = {id}"
        )
        .select_one_as()
        .await?;
        let Some((name, photo_url, last_listed_on)) = deputy else {
            return Ok(None);
        };

        let months: Vec<(i16, i16, i16, i64, i64)> = db::query!(
            "SELECT year, month, exercise_days, base_quota_cents, used_cents FROM deputy_months
             WHERE snapshot_id = {snapshot_id} AND deputy_id = {id} ORDER BY year, month"
        )
        .select_as()
        .await?;
        let months: Vec<_> = months
            .into_iter()
            .map(|(year, month, exercise_days, base_quota_cents, used_cents)| {
                let month = (i32::from(year), month as u8);

                DeputyMonth {
                    month,
                    totals: PeriodUse {
                        deputy_id: id,
                        exercise_days: i64::from(exercise_days),
                        month_units: cota_core::quota::month_units(exercise_days as u8, month.0, month.1),
                        base_quota_cents,
                        used_cents,
                    },
                }
            })
            .collect();
        if !months.iter().any(|month| month.totals.is_deputy()) {
            return Ok(None);
        }

        let terms: Vec<(i32, String, civil::Date, Option<civil::Date>)> = db::query!(
            "SELECT legislature, state, first_day, last_day FROM deputy_terms
             WHERE registry_import_id = {registry_import_id} AND deputy_id = {id} ORDER BY first_day"
        )
        .select_as()
        .await?;
        let parties: Vec<(String, civil::Date, Option<civil::Date>)> = db::query!(
            "SELECT party, first_day, last_day FROM deputy_parties
             WHERE registry_import_id = {registry_import_id} AND deputy_id = {id} ORDER BY first_day"
        )
        .select_as()
        .await?;

        Ok(Some(Self {
            id,
            name,
            photo_url,
            last_listed_on,
            terms: terms
                .into_iter()
                .map(|(legislature, state, first_day, last_day)| Term {
                    legislature,
                    state,
                    first_day,
                    last_day,
                })
                .collect(),
            parties: parties.into_iter().map(Days::new).collect(),
            months,
        }))
    }

    pub fn path(&self) -> String {
        people::path(self.id, &self.name)
    }

    /// The period the page opens in. Whoever was found has been in office, so there always is one.
    pub fn default_period(&self, timeline: &Timeline) -> Period {
        timeline
            .default_period_of(&self.months_in_office().collect::<Vec<_>>())
            .unwrap_or(timeline.default_period())
    }

    /// The address of the deputy's expenses with these filters.
    pub fn expenses_url(&self, timeline: &Timeline, filters: &ExpenseFilters) -> String {
        let is_default = filters.span == self.default_period(timeline).into();
        let [(name, period), from, to] = span_parameters(filters.span);

        url_with(
            &format!("{}/despesas", self.path()),
            [
                (name, period.filter(|_| !is_default)),
                from,
                to,
                ("mes", filters.month.map(month_code)),
                ("despesa", filters.expense.map(|expense| expense.code.into())),
                ("fornecedor", filters.supplier.clone()),
                ("pagina", (filters.page > 1).then(|| filters.page.to_string())),
            ],
        )
    }

    pub fn url(&self, timeline: &Timeline, period: Period) -> String {
        let is_default = period == self.default_period(timeline);

        url_with(&self.path(), [("periodo", (!is_default).then(|| period.to_string()))])
    }

    /// The address to share, which has the period even when it is the default. The default changes,
    /// and the address must go on showing what was shared.
    pub fn shared_url(&self, period: Period) -> String {
        url_with(&self.path(), [("periodo", Some(period.to_string()))])
    }

    /// The address of the page that shares a period.
    pub fn sharing_url(&self, timeline: &Timeline, period: Period) -> String {
        let is_default = period == self.default_period(timeline);

        url_with(
            &format!("{}/compartilhar", self.path()),
            [("periodo", (!is_default).then(|| period.to_string()))],
        )
    }

    /// The periods to choose from: every one of a legislature the deputy was in, and the current.
    pub fn choices(&self, timeline: &Timeline, span: impl Into<Span>, url: impl Fn(Period) -> String) -> PeriodChoices {
        let span = span.into();
        let mut legislatures: Vec<_> = self
            .months_in_office()
            .map(|(year, month)| legislature(year, month))
            .chain([span.legislature()])
            .collect();
        legislatures.sort_unstable();
        legislatures.dedup();

        PeriodChoices::new(timeline, &legislatures, span, url)
    }

    fn months_in_office(&self) -> impl Iterator<Item = Month> {
        self.months
            .iter()
            .filter(|month| month.totals.is_deputy())
            .map(|month| month.month)
    }

    fn months_between(&self, (first, last): (Month, Month)) -> impl Iterator<Item = &DeputyMonth> {
        self.months
            .iter()
            .filter(move |month| (first..=last).contains(&month.month))
    }

    /// Whether the deputy was in office in any of these months.
    pub fn was_in_office(&self, months: (Month, Month)) -> bool {
        self.sum(months).is_deputy()
    }

    /// Whether a month came after the last check with someone the Chamber stopped listing.
    pub fn is_later(&self, (year, month): Month) -> bool {
        self.last_listed_on
            .is_some_and(|day| date(day) < Date::first_of_month(year, month))
    }

    /// What was used in the months that can't be compared.
    fn later_cents(&self, months: (Month, Month)) -> i64 {
        self.months_between(months)
            .filter(|month| self.is_later(month.month))
            .map(|month| month.totals.used_cents)
            .sum()
    }

    /// The months that can be compared.
    fn sum(&self, months: (Month, Month)) -> PeriodUse {
        self.months_between(months)
            .filter(|month| !self.is_later(month.month))
            .fold(
                PeriodUse {
                    deputy_id: self.id,
                    ..PeriodUse::default()
                },
                |sum, month| PeriodUse {
                    deputy_id: self.id,
                    exercise_days: sum.exercise_days + month.totals.exercise_days,
                    month_units: sum.month_units + month.totals.month_units,
                    base_quota_cents: sum.base_quota_cents + month.totals.base_quota_cents,
                    used_cents: sum.used_cents + month.totals.used_cents,
                },
            )
    }

    /// The state and the party on the last day in office until a day, or on the first day in office
    /// if it came later.
    fn mandate_until(&self, end: Date) -> (&str, &str) {
        let last = self
            .terms
            .iter()
            .filter(|term| date(term.first_day) <= end)
            .map(|term| (term, term.last_day.map_or(end, |day| date(day).min(end))))
            .max_by_key(|(_, day)| *day)
            .or_else(|| self.terms.first().map(|term| (term, date(term.first_day))));
        let Some((term, day)) = last else {
            return ("", "");
        };
        let party = self
            .parties
            .iter()
            .rfind(|party| date(party.first_day) <= day)
            .or(self.parties.first());

        (&term.state, party.map_or("", |party| &party.name))
    }

    fn standing(&self, timeline: &Timeline, period: Period) -> Standing<'_> {
        let started = timeline.started(period);
        let settled = timeline.settled(period);
        let settled_use = settled.map(|months| self.sum(months)).unwrap_or_default();
        let has_expenses = self.months_between(started).any(|month| month.totals.used_cents != 0);
        let was_in_office = self.was_in_office(started);
        let status = match (settled_use.is_deputy(), was_in_office, has_expenses) {
            (true, ..) => Status::Settled,
            (_, true, _) => Status::Unsettled,
            (.., true) => Status::Adjustments,
            _ => Status::Absent,
        };
        let last_month = settled
            .filter(|_| status == Status::Settled)
            .map_or(started.1, |(_, last)| last);
        let (state, party) = self.mandate_until(Date::last_of_month(last_month.0, last_month.1));

        Standing {
            started,
            settled,
            settled_use,
            has_expenses,
            was_in_office,
            status,
            state,
            party,
        }
    }

    /// The card of a period, with the numbers of the deputy's page.
    pub fn card(&self, version: &Version, site: &Site, period: Period) -> Result<Card, NoCard> {
        let timeline = version.timeline();
        let standing = self.standing(&timeline, period);
        let settled_use = standing.settled_use;
        let settled = match (standing.status, standing.settled) {
            (Status::Settled, Some(settled)) => settled,
            (Status::Adjustments, _) => return Err(NoCard::Adjustments),
            (Status::Absent, _) => return Err(NoCard::Absent),
            _ => return Err(NoCard::Unsettled),
        };
        if settled_use.used_cents < 0 {
            return Err(NoCard::Credits);
        }

        Ok(Card {
            name: self.name.clone(),
            party: standing.party.into(),
            state: states::name(standing.state).unwrap_or_default().into(),
            of_state: states::of(standing.state).unwrap_or_default().into(),
            period,
            settled,
            is_closed: timeline.is_closed(period),
            share: settled_use.share_tenths().unwrap_or_default(),
            used_cents: settled_use.used_cents,
            base_quota_cents: settled_use.base_quota_cents,
            exercise_days: settled_use.exercise_days,
            verified_on: date(version.verified_on),
            site_name: site.name.clone(),
            host: site.host().into(),
        })
    }

    fn bars(&self, timeline: &Timeline, period: Period) -> Vec<Bar> {
        let (first, last) = timeline.started(period);
        let mut bars: Vec<Bar> = Vec::new();
        for (year, month) in cota_core::period::months(first, last) {
            let number = period.is_year().then_some(month);
            if bars.last().is_none_or(|bar| (bar.year, bar.month) != (year, number)) {
                bars.push(Bar {
                    year,
                    month: number,
                    ..Bar::default()
                });
            }
            let Some(bar) = bars.last_mut() else { continue };
            let totals = self
                .months
                .iter()
                .find(|other| other.month == (year, month))
                .map(|month| month.totals)
                .unwrap_or_default();
            bar.was_in_office |= totals.is_deputy();
            if timeline.is_settled((year, month)) {
                bar.settled_cents += totals.used_cents;
                bar.base_quota_cents += totals.base_quota_cents;
            } else {
                bar.has_partial = true;
                bar.partial_cents += totals.used_cents;
            }
        }

        bars
    }
}

impl Days {
    fn new((name, first_day, last_day): (String, civil::Date, Option<civil::Date>)) -> Self {
        Self {
            name,
            first_day,
            last_day,
        }
    }

    fn overlaps(&self, first: Date, last: Date) -> bool {
        date(self.first_day) <= last && self.last_day.is_none_or(|day| date(day) >= first)
    }
}

/// What a deputy did in a period.
struct Standing<'a> {
    started: (Month, Month),
    settled: Option<(Month, Month)>,
    settled_use: PeriodUse,
    has_expenses: bool,
    was_in_office: bool,
    status: Status,
    state: &'a str,
    party: &'a str,
}

pub async fn build(version: &Version, record: &Record, period: Period) -> laravel::Result<Profile> {
    let timeline = version.timeline();
    let Standing {
        started,
        settled,
        settled_use,
        has_expenses,
        was_in_office,
        status,
        state,
        party,
    } = record.standing(&timeline, period);
    let (first_of_legislature, last_of_legislature) = legislature_days(period.legislature());
    let scope = |(first, last)| ExpenseScope {
        snapshot_id: version.snapshot_id,
        deputy_id: record.id,
        period,
        first,
        last,
        categories: None,
        supplier: None,
    };
    let later_cents = settled.map_or(0, |months| record.later_cents(months));
    let categories = match settled {
        Some(months) => categories(version, record, period, months).await?,
        None => Vec::new(),
    };
    let usage = match status {
        Status::Settled => Some(usage(version, period, &settled_use).await?),
        _ => None,
    };
    let mut parties: Vec<_> = record
        .parties
        .iter()
        .filter(|party| party.overlaps(first_of_legislature, last_of_legislature))
        .cloned()
        .collect();
    parties.reverse();
    if parties.len() < 2 {
        parties.clear();
    }

    Ok(Profile {
        name: record.name.clone(),
        party: party.into(),
        state: states::name(state).unwrap_or_default(),
        of_state: states::of(state).unwrap_or_default(),
        photo_url: record.photo_url.clone(),
        initials: initials(&record.name),
        terms: record
            .terms
            .iter()
            .rev()
            .filter(|term| term.legislature == period.legislature())
            .map(|term| Days::new((String::new(), term.first_day, term.last_day)))
            .collect(),
        period: record.choices(&timeline, period, |period| record.url(&timeline, period)),
        status,
        used_cents: (usage.is_some() || !categories.is_empty()).then_some(settled_use.used_cents + later_cents),
        last_listed_on: record.last_listed_on,
        later_cents,
        usage,
        ranking_url: RankingFilters::new(period).url(&timeline),
        compare_url: Choices {
            ids: vec![record.id],
            period,
            search: None,
        }
        .url(&timeline),
        sharing_url: record
            .card(version, &Site::current(), period)
            .is_ok()
            .then(|| record.sharing_url(&timeline, period)),
        roles: roles(version, record.id, started).await?,
        bars: if was_in_office || has_expenses {
            record.bars(&timeline, period)
        } else {
            Vec::new()
        },
        categories,
        suppliers: match settled {
            Some(months) => expenses::top_suppliers(scope(months), TOP_SUPPLIERS).await?,
            None => Vec::new(),
        },
        expenses: expenses::list(scope(started), &timeline, RECENT_EXPENSES, 0).await?,
        expenses_url: record.expenses_url(&timeline, &ExpenseFilters::new(period)),
        parties,
        periods_in_office: if status == Status::Absent {
            periods_in_office(record, &timeline)
        } else {
            Vec::new()
        },
        chamber_url: format!("https://www.camara.leg.br/deputados/{}", record.id),
    })
}

/// The position among everyone comes from the same list the ranking uses.
async fn usage(version: &Version, period: Period, settled_use: &PeriodUse) -> laravel::Result<Usage> {
    let everyone: Vec<_> = people::in_office(version, period)
        .await?
        .iter()
        .map(|person| person.period_use(None))
        .collect();
    let positions = rank(&everyone, Measure::QuotaShare, Direction::HighestUse, MIN_EXERCISE_DAYS);
    let share = settled_use.share_tenths().unwrap_or_default();

    Ok(Usage {
        share,
        is_above_quota: share > 1000,
        used_cents: settled_use.used_cents,
        base_quota_cents: settled_use.base_quota_cents,
        average_cents: settled_use.monthly_average_cents().unwrap_or_default(),
        exercise_days: settled_use.exercise_days,
        min_exercise_days: MIN_EXERCISE_DAYS,
        position: positions
            .iter()
            .find(|position| position.deputy_id == settled_use.deputy_id)
            .map(|position| position.position),
        compared: positions.len(),
    })
}

/// From the most to the least used, without the ones that add up to nothing.
async fn categories(
    version: &Version,
    record: &Record,
    period: Period,
    (first, last): (Month, Month),
) -> laravel::Result<Vec<CategoryUse>> {
    let (snapshot_id, deputy_id, timeline) = (version.snapshot_id, record.id, version.timeline());
    let ((first_year, first_month), (last_year, last_month)) = (first, last);
    let (first_month, last_month) = (i32::from(first_month), i32::from(last_month));
    let rows: Vec<(String, i64)> = db::query!(
        "SELECT category, sum(used_cents)::bigint FROM category_months
         WHERE snapshot_id = {snapshot_id} AND deputy_id = {deputy_id}
           AND (year, month) BETWEEN ({first_year}, {first_month}) AND ({last_year}, {last_month})
         GROUP BY category HAVING sum(used_cents) <> 0 ORDER BY 2 DESC, 1"
    )
    .select_as()
    .await?;
    let total = rows.iter().map(|(_, used_cents)| used_cents).sum();

    Ok(rows
        .into_iter()
        .filter_map(|(code, used_cents)| {
            let category = Category::from_code(&code)?;
            let filters = ExpenseFilters {
                expense: DEPUTY_EXPENSES
                    .into_iter()
                    .find(|filter| filter.categories == [category]),
                ..ExpenseFilters::new(period)
            };

            Some(CategoryUse {
                label: category_label(category),
                used_cents,
                share: share_tenths(used_cents, total),
                url: Some(record.expenses_url(&timeline, &filters)),
            })
        })
        .collect())
}

/// The roles in the started months of the period, from the newest to the oldest.
async fn roles(version: &Version, deputy_id: i32, (first, last): (Month, Month)) -> laravel::Result<Vec<Days>> {
    let registry_import_id = version.registry_import_id;
    let rows: Vec<(String, String, String, civil::Date, Option<civil::Date>)> = db::query!(
        "SELECT role, body_type, body, first_day, last_day FROM deputy_roles
         WHERE registry_import_id = {registry_import_id} AND deputy_id = {deputy_id}
         ORDER BY first_day DESC, position"
    )
    .select_as()
    .await?;
    let first = Date::first_of_month(first.0, first.1);
    let last = Date::last_of_month(last.0, last.1).min(date(version.calculated_on));

    Ok(rows
        .into_iter()
        .filter_map(|(role, body_type, body, first_day, last_day)| {
            let name = role_name(Role::from_code(&role)?, BodyType::from_code(&body_type)?, &body);

            Some(Days::new((name, first_day, last_day)))
        })
        .filter(|role| role.overlaps(first, last))
        .collect())
}

/// Such as `Vice-líder do partido: PEX`.
fn role_name(role: Role, body_type: BodyType, body: &str) -> String {
    let title = match role {
        Role::Leader => "Líder",
        Role::ViceLeader => "Vice-líder",
        Role::FirstViceLeader => "1º vice-líder",
        Role::Representative => "Representante",
        Role::Chair => "Presidente",
        Role::ViceChair => "Vice-presidente",
        Role::FirstViceChair => "1º vice-presidente",
        Role::SecondViceChair => "2º vice-presidente",
        Role::ThirdViceChair => "3º vice-presidente",
        Role::FirstSubstituteSecretary => "1º suplente de secretário",
        Role::SecondSubstituteSecretary => "2º suplente de secretário",
        Role::ThirdSubstituteSecretary => "3º suplente de secretário",
        Role::FourthSubstituteSecretary => "4º suplente de secretário",
    };
    let body = body.replace(" na CD", " na Câmara").replace(" no CN", " no Congresso");

    match body_type {
        BodyType::Party => format!("{title} do partido: {body}"),
        BodyType::Bloc => format!("{title} do bloco: {body}"),
        _ => format!("{title}: {body}"),
    }
}

fn periods_in_office(record: &Record, timeline: &Timeline) -> Vec<Choice> {
    let mut years: Vec<_> = record
        .months_in_office()
        .map(|(year, month)| match Period::Year(year) {
            // The January that ends a legislature is only in the legislature...
            period if period.contains((year, month)) => period,
            _ => Period::Legislature(legislature(year, month)),
        })
        .collect();
    years.dedup();

    years
        .into_iter()
        .map(|period| {
            let choices = PeriodChoices::new(timeline, &[], period, |_| String::new());

            Choice::new(choices.label, record.url(timeline, period), false)
        })
        .collect()
}

/// The first letters of the first and the last name.
fn initials(name: &str) -> String {
    let mut words = name
        .split_whitespace()
        .filter(|word| word.chars().next().is_some_and(char::is_uppercase));
    let first = words.next();

    first
        .into_iter()
        .chain(words.next_back())
        .filter_map(|word| word.chars().next())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_come_from_the_first_and_the_last_name() {
        for (name, expected) in [("Ana Inventada", "AI"), ("Zé", "Z"), ("Ágata Lima da Silva", "ÁS")] {
            assert_eq!(initials(name), expected);
        }
    }

    #[test]
    fn roles_say_where_they_are() {
        for (role, body_type, body, expected) in [
            (Role::ViceLeader, BodyType::Party, "PEX", "Vice-líder do partido: PEX"),
            (Role::Leader, BodyType::Bloc, "PEX, PFI", "Líder do bloco: PEX, PFI"),
            (
                Role::Leader,
                BodyType::Minority,
                "Minoria no CN",
                "Líder: Minoria no Congresso",
            ),
            (
                Role::Chair,
                BodyType::Committee,
                "Comissão do Esporte",
                "Presidente: Comissão do Esporte",
            ),
        ] {
            assert_eq!(role_name(role, body_type, body), expected);
        }
    }
}
