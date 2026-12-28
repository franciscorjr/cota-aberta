use laravel::context;
use laravel::head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::middleware::CANONICAL_URL;
use crate::services::site::choices::{Choice, MonthChoices, PeriodChoices, with_all};
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, MEASURES, RankingFilters, RankingQuery};
use crate::services::site::sharing::page_head;
use crate::services::site::states::STATES;
use crate::services::site::{notes, overview, people, ranking, version};

pub async fn index(Query(query): Query<RankingQuery>) -> laravel::Result<Page> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let timeline = version.timeline();
    let filters = RankingFilters::read(query, &timeline);
    let mut people = people::in_office(&version, filters.span).await?;
    if filters.name.is_some() {
        people.extend(people::newcomers(&version, filters.span).await?);
    }
    let min_days = timeline.min_exercise_days(filters.span);
    let ranking = ranking::build(&people, filters, min_days);
    let filters = &ranking.filters;
    let is_scoped = filters.state.is_some() || filters.party.is_some() || filters.name.is_some();
    // Next to the deputies of a state or a party, it would look like the sum of the group...
    let total_cents = if is_scoped {
        None
    } else {
        let expense = filters.expense;

        overview::totals(&version, filters.span)
            .await?
            .map(|totals| expense.map_or(totals.iter().sum(), |expense| expense.used_cents(&totals)))
    };

    let url = filters.url(&timeline);
    context::add_hidden(CANONICAL_URL, &url);
    head::merge(
        page_head(
            "Ranking da cota parlamentar",
            "Compare quanto cada deputado federal usou da cota parlamentar, com dados oficiais da Câmara.",
            &url,
        )
        .await?,
    );

    // A new choice always starts at the first page...
    let first_page = RankingFilters {
        page: 1,
        ..filters.clone()
    };
    let url = |change: &dyn Fn(&mut RankingFilters)| {
        let mut changed = first_page.clone();
        change(&mut changed);

        changed.url(&timeline)
    };
    let page_url = |page: usize| {
        (1..=ranking.pages)
            .contains(&page)
            .then(|| url(&|filters| filters.page = page))
    };

    Ok(inertia::render(
        "Ranking",
        props! {
            period => PeriodChoices::new(&timeline, &timeline.legislatures(), filters.span, |period| {
                url(&|filters| filters.set_span(period))
            }),
            months => MonthChoices::new(&timeline, filters.span, filters.fields_without_months(&timeline)),
            rangeNotes => notes::about_range(&timeline, filters.span),
            directions => DIRECTIONS.map(|(_, label, direction)| {
                Choice::new(label, url(&|filters| filters.direction = direction), filters.direction == direction)
            }),
            measures => filters.measures().iter().map(|(_, label, measure)| {
                Choice::new(*label, url(&|filters| filters.measure = *measure), filters.measure == *measure)
            }).collect::<Vec<_>>(),
            measure => MEASURES.iter().find(|(.., measure)| *measure == filters.measure).map(|(code, ..)| *code),
            states => with_all("Todos", url(&|filters| filters.state = None), filters.state.is_none(), STATES.map(
                |(code, name, _)| Choice::new(name, url(&|filters| filters.state = Some(code)), filters.state == Some(code)),
            )),
            parties => with_all(
                "Todos",
                url(&|filters| filters.party = None),
                filters.party.is_none(),
                ranking.parties.iter().map(|party| {
                    let selected = filters.party.as_ref() == Some(party);

                    Choice::new(people::party_name(party), url(&|filters| filters.party = Some(party.clone())), selected)
                }),
            ),
            expenses => with_all(
                "Todas as despesas",
                url(&|filters| filters.expense = None),
                filters.expense.is_none(),
                EXPENSE_FILTERS.map(|expense| {
                    let selected = filters.expense == Some(expense);

                    Choice::new(expense.label, url(&|filters| filters.expense = Some(expense)), selected)
                }),
            ),
            expense => filters.expense.map(|expense| expense.label),
            filterCount => filters.count() + usize::from(!filters.has_default_measure()),
            name => filters.name.as_deref().unwrap_or_default(),
            otherFields => filters.fields_without_name(&timeline),
            clearUrl => (filters.count() > 0 || filters.name.is_some()).then(|| url(&|filters| {
                (filters.state, filters.party, filters.expense, filters.name) = (None, None, None, None);
            })),
            isScoped => is_scoped,
            totalCents => total_cents,
            compared => ranking.compared,
            // A filter never empties the comparison, because the positions are the ones of the whole country...
            whyNobody => (ranking.compared == 0).then(|| notes::too_few_days(&timeline, filters.span)).flatten(),
            shown => ranking.shown,
            page => filters.page,
            pages => ranking.pages,
            previousUrl => page_url(filters.page - 1),
            nextUrl => page_url(filters.page + 1),
            deputies => &ranking.lines,
            unranked => &ranking.unranked,
            above => &ranking.above,
            minExerciseDays => min_days,
            periodDays => timeline.settled_days(filters.span),
        },
    ))
}
