use laravel::context;
use laravel::inertia::{self, Config, Props, RootPage, props};
use laravel::prelude::*;
use laravel::view::Html;

use super::cache_pages::{CANONICAL_URL, SSR_MARKER};
use crate::config::ask::Mode;
use crate::config::mcp::Mcp;
use crate::config::site::Site;
use crate::services::site::{notes, version};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        let marker = if page.ssr() { SSR_MARKER } else { "" };

        page.view("app").with_html("ssr_marker", Html::raw(marker)).render()
    }

    async fn share(&self, _request: &Request) -> laravel::Result<Props> {
        let version = version::current().await?;

        Ok(props! {
            siteName => laravel::config().app.name.clone(),
            owner => laravel::config().section::<Site>().owner(),
            // Whether the pages link to the questions...
            asks => Mode::current().is_public(),
            // Whether the pages link to how to connect an AI...
            connects => laravel::config().section::<Mcp>().enabled,
            withheld => version.as_ref().and_then(|version| notes::withheld(&version.timeline())),
            verifiedOn => version.map(|version| version.verified_on),
        })
    }

    fn configure(&self, config: Config) -> Config {
        // Inertia embeds the page's URL, and cached HTML must not carry one visitor's to another...
        config
            .resolve_url_using(|request| context::get_hidden(CANONICAL_URL).unwrap_or_else(|| request.url().to_owned()))
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
