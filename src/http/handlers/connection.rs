use laravel::context;
use laravel::head;
use laravel::inertia::{self, Page, props};

use crate::config::mcp::Mcp;
use crate::http::middleware::CANONICAL_URL;
use crate::services::site::sharing::{Site, page_head};

const URL: &str = "/conectar-ia";

/// How to ask about the data in an AI that someone already uses, through the MCP server.
pub async fn show() -> laravel::Result<Page> {
    laravel::abort_unless(laravel::config().section::<Mcp>().enabled, 404)?;

    context::add_hidden(CANONICAL_URL, URL);
    head::merge(
        page_head(
            "Conectar uma IA",
            "Como perguntar sobre a cota parlamentar no assistente de IA que você já usa.",
            URL,
        )
        .await?,
    );

    Ok(inertia::render(
        "Connection",
        props! { address => Site::current().absolute("/mcp") },
    ))
}
