use cota_core::timeline::{Period, Timeline};
use laravel::context;
use laravel::head::{self, Head};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::middleware::CANONICAL_URL;
use crate::services::site::filters::read_period;
use crate::services::site::profile::{self, Record};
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

    context::add_hidden(CANONICAL_URL, url);
    head::merge(
        Head::new()
            .title(format!("{}: uso da cota parlamentar", record.name))
            .description(format!(
                "Quanto {} usou da cota parlamentar, em quê e com quem, com dados oficiais da Câmara.",
                record.name
            )),
    );

    Ok(inertia::render("Profile", profile::build(&version, &record, period).await?).into_response())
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
