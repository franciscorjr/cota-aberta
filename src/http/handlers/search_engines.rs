use laravel::prelude::*;

use crate::config::ask::Mode;
use crate::config::mcp::Mcp;
use crate::services::site::people;
use crate::services::site::sharing::Site;
use crate::services::site::version;

const ONE_HOUR: &str = "public, max-age=3600";

/// Lets the search engines read everything. The pages they shouldn't list say so themselves, which
/// only works while they may be read.
pub async fn robots() -> Response {
    let map = Site::current().absolute("/sitemap.xml");

    format!("User-agent: *\nDisallow:\n\nSitemap: {map}\n")
        .with_header("Content-Type", "text/plain; charset=utf-8")
        .with_header("Cache-Control", ONE_HOUR)
}

/// The pages worth listing. Suppliers, comparisons, expenses and filters are left out.
pub async fn sitemap() -> laravel::Result<Response> {
    let site = Site::current();
    let mut paths: Vec<String> = ["/", "/ranking", "/metodologia"].map(Into::into).into();
    if laravel::config().section::<Mcp>().enabled {
        paths.push("/conectar-ia".into());
    }
    if Mode::current().is_public() {
        paths.push("/perguntar".into());
    }
    if let Some(version) = version::current().await? {
        paths.extend(people::everyone(&version).await?.iter().map(people::Listed::path));
    }

    // The paths only have letters without accents, digits and hyphens, so nothing has to be escaped...
    let addresses: String = paths
        .iter()
        .map(|path| format!("<url><loc>{}</loc></url>\n", site.absolute(path)))
        .collect();

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{addresses}</urlset>\n"
    )
    .with_header("Content-Type", "application/xml; charset=utf-8")
    .with_header("Cache-Control", ONE_HOUR))
}
