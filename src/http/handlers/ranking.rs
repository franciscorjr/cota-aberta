use laravel::context;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::middleware::CANONICAL_URL;
use crate::services::site::choices::{Choice, PeriodChoices};
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, MEASURES, RankingFilters, RankingQuery};
use crate::services::site::states::STATES;
use crate::services::site::{people, ranking, version};

pub async fn index(Query(query): Query<RankingQuery>) -> laravel::Result<Page> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let timeline = version.timeline();
    let filters = RankingFilters::read(query, &timeline);
    let people = people::in_office(&version, filters.period).await?;
    let ranking = ranking::build(&people, filters);
    let filters = &ranking.filters;

    context::add_hidden(CANONICAL_URL, filters.url(&timeline));
    head::merge(
        Head::new().title("Ranking da cota parlamentar").description(
            "Compare quanto cada deputado federal usou da cota parlamentar, com dados oficiais da Câmara.",
        ),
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
            period => PeriodChoices::new(&timeline, &timeline.legislatures(), filters.period, |period| {
                url(&|filters| filters.period = period)
            }),
            directions => DIRECTIONS.map(|(_, label, direction)| {
                Choice::new(label, url(&|filters| filters.direction = direction), filters.direction == direction)
            }),
            measures => MEASURES.map(|(_, label, measure)| {
                Choice::new(label, url(&|filters| filters.measure = measure), filters.measure == measure)
            }),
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

                    Choice::new(party, url(&|filters| filters.party = Some(party.clone())), selected)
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
            filterCount => filters.count(),
            clearUrl => (filters.count() > 0).then(|| url(&|filters| {
                (filters.state, filters.party, filters.expense) = (None, None, None);
            })),
            isScoped => filters.state.is_some() || filters.party.is_some(),
            compared => ranking.compared,
            shown => ranking.shown,
            page => filters.page,
            pages => ranking.pages,
            previousUrl => page_url(filters.page - 1),
            nextUrl => page_url(filters.page + 1),
            deputies => &ranking.lines,
        },
    ))
}

fn with_all(label: &str, url: String, selected: bool, choices: impl IntoIterator<Item = Choice>) -> Vec<Choice> {
    std::iter::once(Choice::new(label, url, selected))
        .chain(choices)
        .collect()
}
