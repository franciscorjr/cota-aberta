mod support;

use app::services::site::error_titles::OTHER_ERROR_TITLE;
use laravel::db::query;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{FakeSsr, publish_empty, without_vite_server};

const NOT_FOUND: &str = "Página não encontrada";
const NO_DATA: &str = "Os dados ainda não foram carregados";
/// The ones of the framework, which no page may show.
const REASONS: [&str; 6] = [
    "Bad Request",
    "Not Found",
    "Method Not Allowed",
    "Internal Server Error",
    "Server Error",
    "Service Unavailable",
];

/// Everything that a search engine or a social network reads, with or without JavaScript.
fn assert_title(response: &TestResponse, status: u16, title: &str) {
    response.assert_status(status);
    let html = response.text();
    let head = html.split_once("</head>").unwrap().0;

    assert!(html.contains("<html lang=\"pt-BR\""), "{status}");
    assert_eq!(head.matches("<title").count(), 1, "{status}");
    assert!(
        head.contains(&format!(">{title} · Linceu Parlamentar</title>")),
        "{head}"
    );
    for name in ["og:title", "twitter:title"] {
        assert_eq!(head.matches(&format!("\"{name}\" content=")).count(), 1, "{status}");
        assert!(head.contains(&format!("\"{name}\" content=\"{title}\"")), "{head}");
    }
    // No error says more than its title, and the other tags would be of the page that failed...
    assert!(!head.contains("description\""), "{head}");
    for reason in REASONS {
        assert!(!head.contains(reason), "{reason} of {status}");
    }
}

/// The page of an error that happens before Inertia, which never needs JavaScript.
fn assert_plain_page(response: &TestResponse, status: u16, title: &str) {
    assert_title(response, status, title);
    let html = response.text();

    assert!(html.contains(&format!(">{title}</h1>")), "{html}");
    assert!(html.contains(&format!("Erro {status}")));
    assert!(html.contains("<a href=\"/\">Voltar ao início</a>"));
    for reason in REASONS {
        assert!(!html.contains(reason), "{reason} of {status}");
    }
}

async fn assert_every_error(app: &Application) {
    assert_title(&app.get("/").await, 503, NO_DATA);
    assert_plain_page(&app.get("//build").await, 400, OTHER_ERROR_TITLE);
    let refused = app.post("/").header("Accept", "text/html").await;
    assert_plain_page(&refused, 405, OTHER_ERROR_TITLE);

    publish_empty().await;
    assert_title(&app.get("/nada").await, 404, NOT_FOUND);
    assert_title(&app.get("/deputados/1-ninguem").await, 404, NOT_FOUND);

    query!("DROP TABLE deputy_terms CASCADE").statement().await.unwrap();
    assert_title(&app.get("/ranking").await, 500, OTHER_ERROR_TITLE);
}

#[laravel::test(app = without_vite_server)]
async fn errors_have_their_titles_in_portuguese(app: Application) {
    assert_every_error(&app).await;
    app.get("/ranking").await.assert_inertia().component("Error");
}

#[tokio::test]
async fn errors_rendered_on_the_server_have_the_same_titles() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().with_env("APP_DEBUG", "false").create();

    app.scope(async || {
        assert_every_error(&app).await;
        assert!(ssr.renders() > 0);
    })
    .await;
}

#[laravel::test(app = without_vite_server)]
async fn an_error_before_inertia_has_its_own_page(app: Application) {
    query!("DROP TABLE current_snapshot CASCADE").statement().await.unwrap();

    assert_plain_page(&app.get("/ranking").await, 500, OTHER_ERROR_TITLE);
}
