use laravel::head::{self, Head};
use laravel::inertia::{self, Page};

pub async fn show() -> Page {
    head::merge(
        Head::new()
            .title("Início")
            .description("Veja quanto cada deputado federal usou da cota parlamentar, com dados oficiais da Câmara."),
    );

    inertia::render("Home", ())
}
