use laravel::context;
use laravel::head::{self, Head};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::middleware::CANONICAL_URL;
use crate::services::site::filters::{read_page, read_period};
use crate::services::site::{supplier, version};

/// The parameters of a supplier's page, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct SupplierQuery {
    pub periodo: Option<String>,
    pub pagina: Option<String>,
}

pub async fn show(Params(address): Params<String>, Query(query): Query<SupplierQuery>) -> laravel::Result<Response> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    let cnpj = supplier::read_cnpj(&address).ok_or_else(|| laravel::abort(404))?;
    let supplier = supplier::find(&version, &cnpj)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let default = supplier.default_period(&version).await?;
    let period = read_period(query.periodo.as_deref(), &version.timeline()).unwrap_or(default);
    let page = read_page(query.pagina.as_deref());
    if address != cnpj {
        return Ok(Redirect::to(supplier.url(period, default, page))
            .permanent()
            .into_response()
            .with_header("X-Robots-Tag", "noindex"));
    }

    let title = if supplier.name.is_empty() {
        "Fornecedor não informado".to_owned()
    } else {
        supplier.name.clone()
    };
    let url = |page| supplier.url(period, default, page);
    let urls = [url(1), url(page)];
    let content = supplier::build(&version, supplier, (period, default), page).await?;

    context::add_hidden(CANONICAL_URL, &urls[usize::from(content.page == page)]);
    head::merge(Head::new().title(title).description(
        "Quanto a empresa recebeu da cota parlamentar, e de quais deputados, com dados oficiais da Câmara.",
    ));

    Ok(inertia::render("Supplier", content)
        .into_response()
        .with_header("X-Robots-Tag", "noindex"))
}

/// The slash of a CNPJ written with punctuation splits it in two.
pub async fn show_with_slash(
    Params((start, end)): Params<(String, String)>,
    query: Query<SupplierQuery>,
) -> laravel::Result<Response> {
    show(Params(format!("{start}/{end}")), query).await
}
