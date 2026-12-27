use std::collections::{BTreeSet, HashMap};

use cota_core::ranking::{self, Direction, Measure, PeriodUse};
use cota_core::timeline::Span;
use serde::Serialize;

use super::filters::RankingFilters;
use super::people::{NameSearch, Person, plain};
use super::states;

pub const PER_PAGE: usize = 50;

/// A deputy in the ranking. Shares are in tenths of a percentage point.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    #[serde(skip)]
    pub id: i32,
    pub position: usize,
    pub name: String,
    pub url: String,
    pub party: String,
    pub state: &'static str,
    /// Missing in a range of months.
    pub share: Option<i64>,
    pub used_cents: i64,
    pub average_cents: i64,
    pub exercise_days: i64,
}

/// Someone with too few days in office to have a position.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Unranked {
    pub name: String,
    pub days: i64,
    pub url: String,
}

/// Someone out of the comparison who used more than its first place.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Above {
    pub name: String,
    pub days: i64,
    pub used_cents: i64,
    pub url: String,
}

/// How many people without a position a search shows.
const MAX_UNRANKED: usize = 5;

#[derive(Debug)]
pub struct Ranking {
    /// The filters, now without a party or a page that don't exist.
    pub filters: RankingFilters,
    pub parties: Vec<String>,
    /// How many deputies are compared, whatever the state, the party and the name.
    pub compared: usize,
    /// How many of them the filters show.
    pub shown: usize,
    /// How many of those share the first position, in every page.
    pub first: usize,
    pub pages: usize,
    pub lines: Vec<Line>,
    /// Who the name matches, but has no position. Without a name, nobody.
    pub unranked: Vec<Unranked>,
    /// Only in the largest totals of a range.
    pub above: Vec<Above>,
}

/// Ranks everyone, and only then applies the state, the party and the name, so the position is always the one
/// in the whole country.
pub fn build(people: &[Person], mut filters: RankingFilters, min_days: i64) -> Ranking {
    let parties: BTreeSet<&str> = people.iter().map(|person| person.party.as_str()).collect();
    filters.party = filters.party.filter(|party| parties.contains(party.as_str()));

    let search = filters.name.as_deref().map(NameSearch::new);
    let is_chosen = |person: &Person| {
        filters.state.is_none_or(|state| person.state == state)
            && filters.party.as_ref().is_none_or(|party| person.party == *party)
            && search.as_ref().is_none_or(|search| search.matches(&person.name))
    };

    let categories = filters.expense.map(|filter| filter.categories);
    let uses: Vec<PeriodUse> = people.iter().map(|person| person.period_use(categories)).collect();
    let people_by_id: HashMap<i32, (&Person, &PeriodUse)> = people
        .iter()
        .zip(&uses)
        .map(|(person, period_use)| (person.id, (person, period_use)))
        .collect();
    let positions = ranking::rank(&uses, filters.measure, filters.direction, min_days);
    let compared = positions.len();

    let mut shown: Vec<_> = positions
        .into_iter()
        .map(|position| {
            let (person, period_use) = people_by_id[&position.deputy_id];

            (position.position, person, period_use)
        })
        .filter(|(_, person, _)| is_chosen(person))
        .collect();
    // People in the same position are listed by name, without accents...
    shown.sort_by_cached_key(|(position, person, _)| (*position, plain(&person.name), person.id));

    let mut unranked: Vec<_> = people
        .iter()
        .zip(&uses)
        .filter(|(person, period_use)| search.is_some() && !period_use.is_eligible(min_days) && is_chosen(person))
        .map(|(person, _)| person)
        .collect();
    unranked.sort_by_cached_key(|person| (plain(&person.name), person.id));
    let unranked = unranked
        .into_iter()
        .take(MAX_UNRANKED)
        .map(|person| Unranked {
            name: person.name.clone(),
            days: person.exercise_days,
            url: url(person, &filters),
        })
        .collect();
    let above = above(people, &uses, &filters, min_days);

    let first = shown.partition_point(|(position, ..)| *position == shown[0].0);
    let pages = shown.len().div_ceil(PER_PAGE).max(1);
    if filters.page > pages {
        filters.page = 1;
    }
    let lines = shown
        .iter()
        .skip((filters.page - 1) * PER_PAGE)
        .take(PER_PAGE)
        .map(|(position, person, period_use)| Line {
            id: person.id,
            position: *position,
            name: person.name.clone(),
            url: url(person, &filters),
            party: person.party.clone(),
            state: states::name(&person.state).unwrap_or_default(),
            // Whoever is ranked has days in office, so both exist...
            share: (!filters.span.is_range()).then(|| period_use.share_tenths().unwrap_or_default()),
            used_cents: period_use.used_cents,
            average_cents: period_use.monthly_average_cents().unwrap_or_default(),
            exercise_days: person.exercise_days,
        })
        .collect();

    Ranking {
        parties: parties.into_iter().map(Into::into).collect(),
        compared,
        shown: shown.len(),
        first,
        pages,
        lines,
        unranked,
        above,
        filters,
    }
}

/// The deputy's page, or the expenses that show the number of a range, which that page doesn't have.
fn url(person: &Person, filters: &RankingFilters) -> String {
    match filters.span {
        Span::Period(period) => person.url(period),
        range @ Span::Months(..) => person.expenses_url(range, filters.expense),
    }
}

/// From who used the most, whatever the state, the party and the name.
fn above(people: &[Person], uses: &[PeriodUse], filters: &RankingFilters, min_days: i64) -> Vec<Above> {
    let is_largest_total =
        filters.measure == Measure::TotalUsed && filters.direction == Direction::HighestUse && filters.span.is_range();
    let first = uses
        .iter()
        .filter(|period_use| period_use.is_eligible(min_days))
        .map(|period_use| period_use.used_cents)
        .max();
    let Some(first) = first.filter(|_| is_largest_total) else {
        return Vec::new();
    };
    let mut above: Vec<_> = people
        .iter()
        .zip(uses)
        .filter(|(_, period_use)| !period_use.is_eligible(min_days) && period_use.used_cents > first)
        .map(|(person, period_use)| Above {
            name: person.name.clone(),
            days: person.exercise_days,
            used_cents: period_use.used_cents,
            url: url(person, filters),
        })
        .collect();
    above.sort_by_cached_key(|person| (std::cmp::Reverse(person.used_cents), plain(&person.name)));

    above
}
