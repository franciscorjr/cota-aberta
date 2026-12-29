//! The addresses of what is shared outside the site.

use cota_core::card::{Card, Format};
use cota_core::timeline::Period;
use laravel::config::app::App;
use laravel::head::schema::{Organization, WebPage, WebSite};
use laravel::head::{Head, ImageType, OgImage};
use sha2::{Digest, Sha256};

use super::people::plain;
use super::version::{self, Version};
use crate::services::build::Build;
use crate::services::card::svg::{SITE_SIZE, site_alternative_text};
use crate::support::hex;

const MARK_LENGTH: usize = 12;
const LANGUAGE: &str = "pt-BR";

/// The site as it is known outside. Never the host of a request, which one visitor could send and
/// the cache would give to every other.
pub struct Site {
    pub name: String,
    url: String,
}

impl Site {
    pub fn current() -> Self {
        let config = laravel::config();
        let app = config.section::<App>();

        Self {
            name: app.name.clone(),
            url: app.url.trim_end_matches('/').to_owned(),
        }
    }

    pub fn absolute(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    /// Where an AI asks about the data.
    pub fn mcp_address(&self) -> String {
        self.absolute("/mcp")
    }

    /// The name for programs and files, only with letters without accents, digits and hyphens.
    pub fn slug(&self) -> String {
        plain(&self.name)
    }

    /// The address without `https://`.
    pub fn host(&self) -> &str {
        self.url
            .split_once("://")
            .map_or(self.url.as_str(), |(_, address)| address)
    }

    /// Changes with anything that an image may show, so that each address always has the same image.
    pub fn mark(&self, build: &Build, version: &Version) -> String {
        let source = format!("{}|{}|{}|{}", build.id, version.snapshot_id, version.run_id, self.url);

        hex(&Sha256::digest(source))[..MARK_LENGTH].to_owned()
    }
}

pub fn card_path(mark: &str, deputy_id: i32, period: Period, format: Format) -> String {
    format!("/cartoes/{mark}/{deputy_id}/{period}/{}.png", format.code())
}

/// The name of a saved image, only with letters without accents, digits and hyphens.
pub fn file_name(card: &Card) -> String {
    format!("{}-{}-{}.png", plain(&card.site_name), plain(&card.name), card.period)
}

/// The same, for the image of the pages without a card.
pub fn site_file_name(site: &Site) -> String {
    format!("{}-site.png", site.slug())
}

pub fn site_path(mark: &str) -> String {
    format!("/cartoes/{mark}/site.png")
}

/// What the social networks and the search engines read in a page without a card.
pub async fn page_head(title: &str, description: &str, path: &str) -> laravel::Result<Head> {
    let site = Site::current();
    let head = head(&site, title, description, path);
    let Some(version) = version::current().await? else {
        return Ok(head);
    };
    let mark = site.mark(&*laravel::resolve::<Build>().await?, &version);

    Ok(head.og_image(image(
        site.absolute(&site_path(&mark)),
        site_alternative_text(&site.name, site.host()),
        SITE_SIZE,
    )))
}

/// The same, in the page of a deputy with a card.
pub async fn card_head(
    title: &str,
    card: &Card,
    path: &str,
    version: &Version,
    deputy_id: i32,
) -> laravel::Result<Head> {
    let site = Site::current();
    let mark = site.mark(&*laravel::resolve::<Build>().await?, version);

    Ok(head(&site, title, &card.description(), path).og_image(image(
        site.absolute(&card_path(&mark, deputy_id, card.period, Format::Preview)),
        card.alternative_text(Format::Preview),
        Format::Preview.size(),
    )))
}

fn head(site: &Site, title: &str, description: &str, path: &str) -> Head {
    let url = site.absolute(path);

    Head::new()
        .title(title)
        // The networks already show the name of the site...
        .og_title(title)
        .description(description)
        .canonical_url(&url)
        .schema(
            WebPage::new()
                .name(title)
                .description(description)
                .url(&url)
                .set("inLanguage", LANGUAGE)
                .set("isPartOf", website(site)),
        )
        .meta("og:url", url)
}

/// Who publishes the site, for the search engines.
pub fn organization(site: &Site) -> Organization {
    Organization::new()
        .name(&site.name)
        .url(site.absolute("/"))
        .logo(site.absolute("/apple-touch-icon.png"))
}

pub fn website(site: &Site) -> WebSite {
    WebSite::new()
        .name(&site.name)
        .url(site.absolute("/"))
        .set("inLanguage", LANGUAGE)
}

fn image(url: String, alternative_text: String, (width, height): (u32, u32)) -> OgImage {
    OgImage::new(url)
        .mime(ImageType::Png)
        .size(width, height)
        .alt(alternative_text)
}
