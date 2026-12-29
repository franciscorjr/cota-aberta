use cota_core::timeline::{Period, Timeline};
use laravel::context;
use laravel::head;
use laravel::head::schema::Person;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::middleware::CANONICAL_URL;
use crate::services::site::filters::read_period;
use crate::services::site::profile::{self, Record};
use crate::services::site::sharing::{Site, card_head, page_head};
use crate::services::site::version::{self, Version};

/// The parameters of a deputy's page, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct ProfileQuery {
    pub periodo: Option<String>,
}

pub async fn show(Params(deputy): Params<String>, Query(query): Query<ProfileQuery>) -> laravel::Result<Response> {
    let (version, record) = find(&deputy).await?;
    let timeline = version.timeline();
    let period = chosen_period(&record, &timeline, query.periodo.as_deref());
    let url = record.url(&timeline, period);
    if !is_address_of(&deputy, &record) {
        return Ok(Redirect::to(url).permanent().into_response());
    }

    let site = Site::current();
    let profile = profile::build(&version, &record, period).await?;
    let title = format!(
        "{}: uso da cota parlamentar {} {}",
        record.name,
        if period.is_year() { "em" } else { "de" },
        profile.period.label
    );
    let head = match record.card(&version, &site, period) {
        Ok(card) => card_head(&title, &card, &url, &version, record.id).await?,
        Err(_) => {
            let description = format!(
                "Quanto {} usou da cota parlamentar, em quê e com quem, com dados oficiais da Câmara.",
                record.name
            );

            page_head(&title, &description, &url).await?
        }
    };
    let mut person = Person::new()
        .name(&record.name)
        .url(site.absolute(&record.path()))
        .same_as([&profile.chamber_url]);
    if let Some(photo) = record.photo_url.as_deref().filter(|url| !url.is_empty()) {
        person = person.image(photo);
    }
    // A shared link keeps its period in the address bar, and has its own entry in the cache...
    let is_chosen = read_period(query.periodo.as_deref(), &timeline).is_some();
    context::add_hidden(CANONICAL_URL, if is_chosen { record.shared_url(period) } else { url });
    // Some networks open this address instead of the one that was sent, and the default period changes...
    head::merge(
        head.schema(person)
            .meta("og:url", site.absolute(&record.shared_url(period))),
    );

    Ok(inertia::render("Profile", profile).into_response())
}

/// Finds a deputy by the start of the address, such as `123-ana-inventada`.
pub async fn find(address: &str) -> laravel::Result<(Version, Record)> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let id = deputy_id(address).ok_or_else(|| laravel::abort(404))?;
    let record = Record::find(&version, id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok((version, record))
}

/// Whether the address has the right name, which may have changed or have been mistyped.
pub fn is_address_of(address: &str, record: &Record) -> bool {
    record.path().strip_prefix("/deputados/") == Some(address)
}

pub fn chosen_period(record: &Record, timeline: &Timeline, value: Option<&str>) -> Period {
    read_period(value, timeline).unwrap_or_else(|| record.default_period(timeline))
}

pub fn deputy_id(address: &str) -> Option<i32> {
    let digits = address.split('-').next()?;

    digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse().ok())?
}
