use laravel::head::{self, Head};
use laravel::inertia::{self, Page};

use crate::services::site::version;

pub async fn show() -> laravel::Result<Page> {
    version::current().await?.ok_or_else(|| laravel::abort(503))?;

    head::merge(
        Head::new()
            .title("Início")
            .description("Veja quanto cada deputado federal usou da cota parlamentar, com dados oficiais da Câmara."),
    );

    Ok(inertia::render("Home", ()))
}
