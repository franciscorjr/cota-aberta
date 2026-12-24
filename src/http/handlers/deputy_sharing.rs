use cota_core::card::{Card, Format};
use laravel::container::Inject;
use laravel::context;
use laravel::head;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Serialize;

use super::deputies::{ProfileQuery, chosen_period, find, is_address_of};
use crate::http::middleware::CANONICAL_URL;
use crate::services::build::Build;
use crate::services::site::sharing::{Site, card_path, file_name, page_head};
use crate::support::encode;

/// The image to send, with the text that goes along.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SharedCard {
    image_url: String,
    alternative_text: String,
    width: u32,
    height: u32,
    file_name: String,
    message: String,
    whatsapp_url: String,
}

impl SharedCard {
    fn new(card: &Card, mark: &str, deputy_id: i32, link: &str) -> Self {
        let (width, height) = Format::Card.size();
        let message = card.message();

        Self {
            image_url: card_path(mark, deputy_id, card.period, Format::Card),
            alternative_text: card.alternative_text(Format::Card),
            width,
            height,
            file_name: file_name(card),
            whatsapp_url: format!("https://wa.me/?text={}", encode(&format!("{message}\n{link}"))),
            message,
        }
    }
}

pub async fn show(
    Params(deputy): Params<String>,
    Query(query): Query<ProfileQuery>,
    build: Inject<Build>,
) -> laravel::Result<Response> {
    let (version, record) = find(&deputy).await?;
    let timeline = version.timeline();
    let period = chosen_period(&record, &timeline, query.periodo.as_deref());
    let url = record.sharing_url(&timeline, period);
    if !is_address_of(&deputy, &record) {
        return Ok(Redirect::to(url)
            .permanent()
            .into_response()
            .with_header("X-Robots-Tag", "noindex"));
    }

    let site = Site::current();
    let link = site.absolute(&record.shared_url(period));
    let (card, reason) = match record.card(&version, &site, period) {
        Ok(card) => {
            let mark = site.mark(&build, &version);

            (Some(SharedCard::new(&card, &mark, record.id, &link)), None)
        }
        Err(reason) => (None, Some(reason)),
    };

    context::add_hidden(CANONICAL_URL, &url);
    head::merge(
        page_head(
            &format!("Compartilhar: {}", record.name),
            &format!("Compartilhe o uso da cota parlamentar de {}.", record.name),
            &url,
        )
        .await?,
    );

    Ok(inertia::render(
        "Share",
        props! {
            name => record.name.clone(),
            profileUrl => record.url(&timeline, period),
            period => record.choices(&timeline, period, |period| record.sharing_url(&timeline, period)),
            card => card,
            reason => reason,
            link => link,
        },
    )
    .into_response()
    .with_header("X-Robots-Tag", "noindex"))
}
