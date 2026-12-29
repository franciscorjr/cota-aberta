use laravel::context;
use laravel::head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::mcp::Mcp;
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::filters::{read_name, url_with};
use crate::services::site::people::Listed;
use crate::services::site::sharing::{Site, organization, page_head, website};
use crate::services::site::{overview, people, quotas, search, states, version};

/// The text to search for, as the visitor sent it.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct SearchQuery {
    pub busca: Option<String>,
}

/// What a search found, with the address each deputy opens.
#[derive(Debug, Serialize)]
pub struct Results {
    pub count: usize,
    pub deputies: Vec<FoundDeputy>,
}

#[derive(Debug, Serialize)]
pub struct FoundDeputy {
    pub name: String,
    pub party: String,
    pub state: &'static str,
    pub url: String,
}

impl Results {
    pub fn new(everyone: &[Listed], text: &str, url: impl Fn(&Listed) -> String) -> Self {
        let found = search::find(everyone, text, search::MAX_FOUND);

        Self {
            count: found.count,
            deputies: found
                .deputies
                .into_iter()
                .map(|deputy| FoundDeputy {
                    name: deputy.name.clone(),
                    party: deputy.party.clone(),
                    state: states::name(&deputy.state).unwrap_or_default(),
                    url: url(deputy),
                })
                .collect(),
        }
    }
}

pub async fn show(Query(query): Query<SearchQuery>) -> laravel::Result<Page> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let text = query.busca.as_deref().and_then(read_name);
    let results = match &text {
        Some(text) => Some(Results::new(&people::everyone(&version).await?, text, Listed::path)),
        None => None,
    };
    let overview = overview::current(&version).await?;

    let url = url_with("/", [("busca", text.clone())]);
    context::add_hidden(CANONICAL_URL, &url);
    let site = Site::current();
    head::merge(
        page_head(
            "Início",
            "Veja como cada deputado federal usa a cota parlamentar, com dados oficiais da Câmara.",
            &url,
        )
        .await?
        // Alone in a conversation, "Início" says nothing...
        .og_title(&site.name)
        .schema(organization(&site))
        .schema(website(&site).set("publisher", organization(&site))),
    );

    Ok(inertia::render(
        "Home",
        props! {
            search => text.unwrap_or_default(),
            results => results,
            categories => overview.as_ref().map(|overview| overview.categories()).unwrap_or_default(),
            overview => overview.map(|overview| json!({
                "first": overview.first,
                "last": overview.last,
                "deputies": overview.deputies,
                "usedCents": overview.used_cents,
            })),
            mcpAddress => laravel::config().section::<Mcp>().enabled.then(|| site.mcp_address()),
            quota => quotas::range(version.verified_on).await?,
        },
    ))
}
