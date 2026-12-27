use laravel::context;
use laravel::head;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use super::home::Results;
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::choices::PeriodChoices;
use crate::services::site::comparison::{self, Choices, ComparisonQuery, MAX_COMPARED, MIN_COMPARED};
use crate::services::site::filters::EXPENSE_FILTERS;
use crate::services::site::people::Listed;
use crate::services::site::sharing::{Site, page_head};
use crate::services::site::{people, version};

pub async fn show(Query(query): Query<ComparisonQuery>) -> laravel::Result<Response> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let timeline = version.timeline();
    let everyone = people::everyone(&version).await?;
    let choices = Choices::read(query, &timeline, &everyone);
    let deputies = comparison::build(&version, &choices, &everyone).await?;
    let address = choices.url(&timeline);

    let results = choices.search.as_deref().map(|text| {
        let others: Vec<Listed> = everyone
            .iter()
            .filter(|deputy| !choices.ids.contains(&deputy.id))
            .cloned()
            .collect();

        Results::new(&others, text, |deputy| choices.with(deputy.id).url(&timeline))
    });

    context::add_hidden(CANONICAL_URL, &address);
    head::merge(
        page_head(
            "Comparar deputados",
            "Compare o uso da cota parlamentar de dois ou três deputados federais, com dados oficiais da Câmara.",
            &address,
        )
        .await?,
    );

    Ok(inertia::render(
        "Comparison",
        props! {
            deputies => deputies,
            minimum => MIN_COMPARED,
            maximum => MAX_COMPARED,
            period => PeriodChoices::new(&timeline, &timeline.legislatures(), choices.period, |period| {
                Choices { period, search: None, ..choices.clone() }.url(&timeline)
            }),
            periodDays => timeline.settled_days(choices.period),
            categories => EXPENSE_FILTERS.map(|filter| filter.label),
            search => choices.search.as_deref().unwrap_or_default(),
            otherFields => choices.fields_without_search(&timeline),
            results => results,
            // Without JavaScript, the browser can't tell the page's address...
            shareUrl => Site::current().absolute(&address),
        },
    )
    .into_response()
    .with_header("X-Robots-Tag", "noindex"))
}
