use cota_core::period::SETTLED_AFTER_DAYS;
use cota_core::ranking::MIN_EXERCISE_DAYS;
use laravel::config::Section;
use laravel::context;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::config::site::Site;
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::methodology;

pub async fn show(site: Section<Site>) -> laravel::Result<Page> {
    let (example, quotas) = methodology::build().await?;

    context::add_hidden(CANONICAL_URL, "/metodologia");
    head::merge(
        Head::new()
            .title("Como fazemos as contas")
            .description("As fontes, as contas e as regras do Cota Aberta, iguais para todos os deputados."),
    );

    Ok(inertia::render(
        "Methodology",
        props! {
            settledAfterDays => SETTLED_AFTER_DAYS,
            minExerciseDays => MIN_EXERCISE_DAYS,
            example => example,
            quotas => quotas,
            contact => site
                .contact_email()
                .map(|email| json!({ "email": email, "owner": site.owner() })),
        },
    ))
}
