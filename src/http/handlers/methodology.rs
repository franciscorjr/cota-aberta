use cota_core::period::SETTLED_AFTER_DAYS;
use cota_core::ranking::MIN_EXERCISE_DAYS;
use laravel::config::Section;
use laravel::context;
use laravel::head;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::config::ask::Mode;
use crate::config::site::Site;
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::methodology;
use crate::services::site::sharing::{self, page_head};

const URL: &str = "/metodologia";

pub async fn show(site: Section<Site>) -> laravel::Result<Page> {
    let (example, quotas) = methodology::build().await?;

    context::add_hidden(CANONICAL_URL, URL);
    head::merge(
        page_head(
            "Como fazemos as contas",
            &format!(
                "As fontes, as contas e as regras do {}, iguais para todos os deputados.",
                sharing::Site::current().name
            ),
            URL,
        )
        .await?,
    );

    Ok(inertia::render(
        "Methodology",
        props! {
            settledAfterDays => SETTLED_AFTER_DAYS,
            minExerciseDays => MIN_EXERCISE_DAYS,
            // They are explained even when no page links to them...
            explainsQuestions => Mode::current().answers(),
            example => example,
            quotas => quotas,
            contact => site
                .contact_email()
                .map(|email| json!({ "email": email, "owner": site.owner() })),
        },
    ))
}
