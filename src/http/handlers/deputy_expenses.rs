use laravel::context;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use super::deputies::{chosen_period, find, is_address_of};
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::choices::{Choice, with_all};
use crate::services::site::expenses::{self, ExpenseScope};
use crate::services::site::filters::{CATEGORY_CODES, ExpenseFilters, month_code, read_month, read_page};
use crate::services::site::profile::category_label;

const PER_PAGE: usize = 50;

/// The parameters of a deputy's expenses, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct ExpensesQuery {
    pub periodo: Option<String>,
    pub mes: Option<String>,
    pub despesa: Option<String>,
    pub pagina: Option<String>,
}

pub async fn index(Params(deputy): Params<String>, Query(query): Query<ExpensesQuery>) -> laravel::Result<Response> {
    let (version, record) = find(&deputy).await?;
    let timeline = version.timeline();
    let period = chosen_period(&record, &timeline, query.periodo.as_deref());
    let (first, last) = timeline.started(period);
    let mut filters = ExpenseFilters {
        period,
        month: read_month(query.mes.as_deref()).filter(|month| (first..=last).contains(month)),
        category: CATEGORY_CODES
            .iter()
            .find(|(code, _)| Some(*code) == query.despesa.as_deref())
            .map(|(_, category)| *category),
        page: read_page(query.pagina.as_deref()),
    };
    if !is_address_of(&deputy, &record) {
        return Ok(Redirect::to(record.expenses_url(&timeline, &filters))
            .permanent()
            .into_response());
    }

    let scope = ExpenseScope {
        snapshot_id: version.snapshot_id,
        deputy_id: record.id,
        first: filters.month.unwrap_or(first),
        last: filters.month.unwrap_or(last),
        category: filters.category,
    };
    let totals = expenses::totals(scope, &timeline).await?;
    let pages = totals.count.div_ceil(PER_PAGE).max(1);
    if filters.page > pages {
        filters.page = 1;
    }
    let expenses = expenses::list(scope, &timeline, PER_PAGE, (filters.page - 1) * PER_PAGE).await?;

    context::add_hidden(CANONICAL_URL, record.expenses_url(&timeline, &filters));
    head::merge(
        Head::new()
            .title(format!("Despesas de {}", record.name))
            .description(format!(
                "As despesas de {} com a cota parlamentar, publicadas pela Câmara.",
                record.name
            )),
    );

    // A new choice always starts at the first page...
    let first_page = ExpenseFilters { page: 1, ..filters };
    let url = |filters: ExpenseFilters| record.expenses_url(&timeline, &filters);
    let page_url = |page: usize| {
        (1..=pages)
            .contains(&page)
            .then(|| url(ExpenseFilters { page, ..filters }))
    };
    let mut months: Vec<_> = cota_core::period::months(first, last).collect();
    months.reverse();

    Ok(inertia::render(
        "DeputyExpenses",
        props! {
            name => &record.name,
            profileUrl => record.url(&timeline, period),
            // The months of a period don't exist in another one...
            period => record.choices(&timeline, period, |period| {
                url(ExpenseFilters { period, month: None, ..first_page })
            }),
            // Named by their codes, such as `2025-03`...
            months => with_all(
                "Todos os meses",
                url(ExpenseFilters { month: None, ..first_page }),
                filters.month.is_none(),
                months.into_iter().map(|month| {
                    let is_selected = filters.month == Some(month);

                    Choice::new(month_code(month), url(ExpenseFilters { month: Some(month), ..first_page }), is_selected)
                }),
            ),
            categories => with_all(
                "Todas as despesas",
                url(ExpenseFilters { category: None, ..first_page }),
                filters.category.is_none(),
                CATEGORY_CODES.map(|(_, category)| Choice::new(
                    category_label(category),
                    url(ExpenseFilters { category: Some(category), ..first_page }),
                    filters.category == Some(category),
                )),
            ),
            clearUrl => (filters.month.is_some() || filters.category.is_some())
                .then(|| url(ExpenseFilters::new(period))),
            hasSettled => timeline.is_settled(scope.first),
            hasPartial => !timeline.is_settled(scope.last),
            settledCents => totals.settled_cents,
            partialCents => totals.partial_cents,
            count => totals.count,
            page => filters.page,
            pages => pages,
            previousUrl => page_url(filters.page - 1),
            nextUrl => page_url(filters.page + 1),
            expenses => &expenses,
        },
    )
    .into_response())
}
