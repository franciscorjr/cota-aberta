//! Two or three deputies side by side, in the order they were chosen.

use cota_core::ranking::{MIN_EXERCISE_DAYS, share_tenths};
use cota_core::timeline::{Period, Timeline};
use serde::Serialize;

use super::filters::{EXPENSE_FILTERS, read_name, read_period};
use super::people::{self, Listed, Person};
use super::states;
use super::version::Version;
use crate::support::encode;

pub const MAX_COMPARED: usize = 3;
pub const MIN_COMPARED: usize = 2;

/// The comparison's URL parameters, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct ComparisonQuery {
    pub ids: Option<String>,
    pub periodo: Option<String>,
    pub busca: Option<String>,
}

/// Valid choices, all of them of people the site knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub ids: Vec<i32>,
    pub period: Period,
    pub search: Option<String>,
}

impl Choices {
    pub fn read(query: ComparisonQuery, timeline: &Timeline, everyone: &[Listed]) -> Self {
        let mut ids: Vec<i32> = Vec::new();
        for id in query.ids.as_deref().unwrap_or_default().split(',').filter_map(read_id) {
            if ids.len() < MAX_COMPARED && !ids.contains(&id) && everyone.iter().any(|deputy| deputy.id == id) {
                ids.push(id);
            }
        }

        Self {
            // Nobody else can be chosen when it is full...
            search: query
                .busca
                .as_deref()
                .and_then(read_name)
                .filter(|_| ids.len() < MAX_COMPARED),
            ids,
            period: read_period(query.periodo.as_deref(), timeline).unwrap_or(timeline.default_period()),
        }
    }

    /// The only URL of these choices. The commas stay as they are, which makes it easier to read.
    pub fn url(&self, timeline: &Timeline) -> String {
        let parameters: Vec<_> = self
            .fields_without_search(timeline)
            .into_iter()
            .chain(self.search.clone().map(|text| ("busca", encode(&text))))
            .map(|(name, value)| format!("{name}={value}"))
            .collect();

        if parameters.is_empty() {
            "/comparar".into()
        } else {
            format!("/comparar?{}", parameters.join("&"))
        }
    }

    /// The address with the period even when it is the default, which changes with time.
    pub fn lasting_url(&self) -> String {
        let ids: Vec<_> = self.ids.iter().map(i32::to_string).collect();

        format!("/comparar?ids={}&periodo={}", ids.join(","), self.period)
    }

    /// What the search form sends with the text to keep the other choices.
    pub fn fields_without_search(&self, timeline: &Timeline) -> Vec<(&'static str, String)> {
        let ids: Vec<_> = self.ids.iter().map(i32::to_string).collect();
        let mut fields = Vec::new();
        if !ids.is_empty() {
            fields.push(("ids", ids.join(",")));
        }
        if self.period != timeline.default_period() {
            fields.push(("periodo", self.period.to_string()));
        }

        fields
    }

    pub fn with(&self, id: i32) -> Self {
        let mut ids = self.ids.clone();
        ids.push(id);

        Self {
            ids,
            search: None,
            period: self.period,
        }
    }

    pub fn without(&self, id: i32) -> Self {
        Self {
            ids: self.ids.iter().copied().filter(|other| *other != id).collect(),
            search: None,
            period: self.period,
        }
    }
}

fn read_id(text: &str) -> Option<i32> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());

    is_number.then(|| text.parse().ok())?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub name: String,
    pub party: String,
    pub state: &'static str,
    pub url: String,
    pub remove_url: String,
    pub status: Status,
    /// Of the settled months. Missing when the deputy wasn't in office in any of them.
    pub usage: Option<Usage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Settled,
    /// In office only in months that aren't settled yet.
    Unsettled,
    Absent,
}

/// The deputy's measures. Shares are in tenths of a percentage point.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub share: i64,
    pub used_cents: i64,
    pub average_cents: i64,
    pub base_quota_cents: i64,
    /// Only for who was in office for too few days to be ranked.
    pub few_days: Option<i64>,
    pub categories: Vec<CategoryPart>,
}

/// A kind of expense, in the order of the page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryPart {
    pub used_cents: i64,
    /// Missing when the total isn't positive.
    pub share: Option<i64>,
    /// The expenses that add up to it.
    pub url: String,
}

impl Usage {
    fn new(person: &Person, period: Period) -> Self {
        let totals = person.period_use(None);

        Self {
            // Whoever has a settled month in office has a base quota...
            share: totals.share_tenths().unwrap_or_default(),
            used_cents: totals.used_cents,
            average_cents: totals.monthly_average_cents().unwrap_or_default(),
            base_quota_cents: totals.base_quota_cents,
            few_days: (totals.exercise_days < MIN_EXERCISE_DAYS).then_some(totals.exercise_days),
            categories: EXPENSE_FILTERS
                .iter()
                .map(|filter| {
                    let used_cents = filter.used_cents(&person.category_cents);

                    CategoryPart {
                        used_cents,
                        share: share_tenths(used_cents, totals.used_cents),
                        url: person.expenses_url(period.into(), Some(*filter)),
                    }
                })
                .collect(),
        }
    }
}

pub async fn build(version: &Version, choices: &Choices, everyone: &[Listed]) -> laravel::Result<Vec<Compared>> {
    if choices.ids.is_empty() {
        return Ok(Vec::new());
    }
    let timeline = version.timeline();
    let settled = people::in_office(version, choices.period).await?;
    let newcomers = people::newcomers(version, choices.period).await?;

    Ok(choices
        .ids
        .iter()
        .filter_map(|id| {
            let listed = everyone.iter().find(|deputy| deputy.id == *id)?;
            let of = |people: &[Person]| people.iter().find(|person| person.id == *id).cloned();
            let (status, person) = match (of(&settled), of(&newcomers)) {
                (Some(person), _) => (Status::Settled, Some(person)),
                (None, Some(person)) => (Status::Unsettled, Some(person)),
                (None, None) => (Status::Absent, None),
            };
            let (party, state) = match &person {
                Some(person) => (&person.party, &person.state),
                None => (&listed.party, &listed.state),
            };

            Some(Compared {
                name: listed.name.clone(),
                party: party.clone(),
                state: states::name(state).unwrap_or_default(),
                url: person.as_ref().map_or_else(
                    || format!("{}?periodo={}", listed.path(), choices.period),
                    |person| person.url(choices.period),
                ),
                remove_url: choices.without(*id).url(&timeline),
                status,
                usage: person
                    .filter(|_| status == Status::Settled)
                    .map(|person| Usage::new(&person, choices.period)),
            })
        })
        .collect())
}
