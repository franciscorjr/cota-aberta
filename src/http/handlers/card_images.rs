use cota_core::card::Format;
use laravel::container::Inject;
use laravel::prelude::*;

use super::deputies::deputy_id;
use crate::services::build::Build;
use crate::services::card::image::{ImageError, Images, MAX_WAIT, text_width};
use crate::services::card::svg;
use crate::services::site::filters::read_period;
use crate::services::site::people::plain;
use crate::services::site::profile::Record;
use crate::services::site::sharing::{Site, card_path, site_path};
use crate::services::site::version;

const FOREVER: &str = "public, max-age=31536000, immutable";
const NEVER: &str = "no-store";

pub async fn show(
    Params((mark, deputy, period, file)): Params<(String, String, String, String)>,
    build: Inject<Build>,
    images: Inject<Images>,
) -> laravel::Result<Response> {
    let Some(version) = version::current().await? else {
        return Ok(unavailable());
    };
    let site = Site::current();
    let (Some(id), Some(period), Some(format)) = (
        deputy_id(&deputy).filter(|id| id.to_string() == deputy),
        read_period(Some(&period), &version.timeline()),
        file.strip_suffix(".png").and_then(Format::from_code),
    ) else {
        return Ok(missing());
    };
    let Some(record) = Record::find(&version, id).await? else {
        return Ok(missing());
    };
    let Ok(card) = record.card(&version, &site, period) else {
        return Ok(missing());
    };

    let current = site.mark(&build, &version);
    if mark != current {
        return Ok(moved(&card_path(&current, id, period, format)));
    }

    let name = format!("{}-{period}", plain(&card.name));
    let png = images.png(move || svg::card(&card, format, &text_width)).await;

    image(png, &name)
}

/// The image of the pages without a card.
pub async fn site(
    Params(mark): Params<String>,
    build: Inject<Build>,
    images: Inject<Images>,
) -> laravel::Result<Response> {
    let Some(version) = version::current().await? else {
        return Ok(unavailable());
    };
    let site = Site::current();
    let current = site.mark(&build, &version);
    if mark != current {
        return Ok(moved(&site_path(&current)));
    }

    image(
        images
            .png(move || svg::site(&site.name, site.host(), &text_width))
            .await,
        "site",
    )
}

fn image(png: laravel::Result<Vec<u8>>, name: &str) -> laravel::Result<Response> {
    match png {
        Ok(png) => Ok(png
            .into_response()
            .with_header("Content-Type", "image/png")
            .with_header("Cache-Control", FOREVER)
            .with_header(
                "Content-Disposition",
                format!("inline; filename=\"cota-aberta-{name}.png\""),
            )),
        Err(error) if matches!(error.downcast_ref(), Some(ImageError::Busy)) => Ok(unavailable()),
        Err(error) => Err(error),
    }
}

/// An old address shows the current image, and never an old number. The marks are different, so it
/// never leads to itself.
fn moved(path: &str) -> Response {
    Redirect::to(path).into_response().with_header("Cache-Control", NEVER)
}

fn missing() -> Response {
    (StatusCode::NOT_FOUND, "Imagem não encontrada.")
        .into_response()
        .with_header("Cache-Control", NEVER)
}

fn unavailable() -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, "Tente de novo em alguns segundos.")
        .into_response()
        .with_header("Cache-Control", NEVER)
        .with_header("Retry-After", MAX_WAIT.as_secs().to_string())
}
