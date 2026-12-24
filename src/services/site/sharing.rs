//! The addresses of what is shared outside the site.

use cota_core::card::Format;
use cota_core::timeline::Period;
use laravel::config::app::App;
use sha2::{Digest, Sha256};

use super::version::Version;
use crate::services::build::Build;
use crate::support::hex;

const MARK_LENGTH: usize = 12;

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

pub fn site_path(mark: &str) -> String {
    format!("/cartoes/{mark}/site.png")
}
