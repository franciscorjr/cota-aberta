use laravel::context;
use laravel::head;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use cota_core::timeline::Span;

use super::deputies::{chosen_period, find, is_address_of};
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::choices::{Choice, with_all};
use crate::services::site::expenses::{self, ExpenseScope, Totals};
use crate::services::site::filters::{DEPUTY_EXPENSES, ExpenseFilters, month_code, read_month, read_page, read_range};
use crate::services::site::sharing::page_head;
use crate::services::site::supplier;

const PER_PAGE: usize = 50;

/// The parameters of a deputy's expenses, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct ExpensesQuery {
    pub periodo: Option<String>,
    pub de: Option<String>,
    pub ate: Option<String>,
    pub mes: Option<String>,
    pub despesa: Option<String>,
    pub fornecedor: Option<String>,
    pub pagina: Option<String>,
}

pub async fn index(Params(deputy): Params<String>, Query(query): Query<ExpensesQuery>) -> laravel::Result<Response> {
    let (version, record) = find(&deputy).await?;
    let timeline = version.timeline();
    let span = read_range(query.de.as_deref(), query.ate.as_deref(), &timeline)
        .unwrap_or_else(|| chosen_period(&record, &timeline, query.periodo.as_deref()).into());
    let period = span.period();
    // A range only has settled months, as in the ranking...
    let months = match span {
        Span::Period(period) => Some(timeline.started(period)),
        Span::Months(..) => timeline.settled(span),
    };
    let supplier = match query.fornecedor.as_deref().and_then(supplier::read_cnpj) {
        Some(cnpj) => supplier::find(&version, &cnpj).await?,
        None => None,
    };
    let mut filters = ExpenseFilters {
        span,
        month: read_month(query.mes.as_deref())
            .filter(|month| !span.is_range() && months.is_some_and(|(first, last)| (first..=last).contains(month))),
        expense: DEPUTY_EXPENSES
            .into_iter()
            .find(|expense| Some(expense.code) == query.despesa.as_deref()),
        supplier: supplier.as_ref().map(|supplier| supplier.cnpj.clone()),
        page: read_page(query.pagina.as_deref()),
    };
    if !is_address_of(&deputy, &record) {
        return Ok(Redirect::to(record.expenses_url(&timeline, &filters))
            .permanent()
            .into_response());
    }

    let scope = |(first, last)| ExpenseScope {
        snapshot_id: version.snapshot_id,
        deputy_id: record.id,
        period,
        first,
        last,
        categories: filters.expense.map(|expense| expense.categories),
        supplier: supplier.as_ref().map(|supplier| supplier.cnpj.as_str()),
    };
    let shown = filters.month.map(|month| (month, month)).or(months);
    let totals = match shown {
        Some(months) => expenses::totals(scope(months), &timeline).await?,
        None => Totals::default(),
    };
    let pages = totals.count.div_ceil(PER_PAGE).max(1);
    if filters.page > pages {
        filters.page = 1;
    }
    let expenses = match shown {
        Some(months) => expenses::list(scope(months), &timeline, PER_PAGE, (filters.page - 1) * PER_PAGE).await?,
        None => Vec::new(),
    };

    let address = record.expenses_url(&timeline, &filters);
    context::add_hidden(CANONICAL_URL, &address);
    head::merge(
        page_head(
            &format!("Despesas de {}", record.name),
            &format!(
                "As despesas de {} com a cota parlamentar, publicadas pela Câmara.",
                record.name
            ),
            &address,
        )
        .await?,
    );

    // A new choice always starts at the first page...
    let first_page = ExpenseFilters {
        page: 1,
        ..filters.clone()
    };
    let url = |filters: ExpenseFilters| record.expenses_url(&timeline, &filters);
    let page_url = |page: usize| {
        (1..=pages).contains(&page).then(|| {
            url(ExpenseFilters {
                page,
                ..filters.clone()
            })
        })
    };
    let mut months: Vec<_> = months
        .filter(|_| !span.is_range())
        .map(|(first, last)| cota_core::period::months(first, last).collect())
        .unwrap_or_default();
    months.reverse();

    Ok(inertia::render(
        "DeputyExpenses",
        props! {
            name => &record.name,
            profileUrl => record.url(&timeline, period),
            // The months of a period don't exist in another one...
            period => record.choices(&timeline, span, |period| {
                url(ExpenseFilters { span: period.into(), month: None, ..first_page.clone() })
            }),
            // Named by their codes, such as `2025-03`...
            months => with_all(
                "Todos os meses",
                url(ExpenseFilters { month: None, ..first_page.clone() }),
                filters.month.is_none(),
                months.into_iter().map(|month| {
                    let is_selected = filters.month == Some(month);

                    Choice::new(month_code(month), url(ExpenseFilters { month: Some(month), ..first_page.clone() }), is_selected)
                }),
            ),
            categories => with_all(
                "Todas as despesas",
                url(ExpenseFilters { expense: None, ..first_page.clone() }),
                filters.expense.is_none(),
                DEPUTY_EXPENSES.map(|expense| Choice::new(
                    expense.label,
                    url(ExpenseFilters { expense: Some(expense), ..first_page.clone() }),
                    filters.expense == Some(expense),
                )),
            ),
            supplier => supplier.as_ref().map(|supplier| json!({
                "name": supplier.name,
                "removeUrl": url(ExpenseFilters { supplier: None, ..first_page.clone() }),
            })),
            clearUrl => (filters.month.is_some() || filters.expense.is_some() || filters.supplier.is_some())
                .then(|| url(ExpenseFilters::new(span))),
            // Of the months shown, even when it is only one...
            wasInOffice => shown.is_none_or(|months| record.was_in_office(months)),
            wasListed => shown.is_none_or(|(first, _)| !record.is_later(first)),
            hasSettled => shown.is_some_and(|(first, _)| timeline.is_settled(first)),
            hasPartial => shown.is_some_and(|(_, last)| !timeline.is_settled(last)),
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
