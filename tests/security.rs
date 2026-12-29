#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;
mod support;

use app::http::middleware::CONTENT_SECURITY_POLICY;
use chamber::Registry;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};
use site::{ANA, expense, publish};
use support::{FakeSsr, publish_empty, without_vite_server};

const ANA_PAGE: &str = "/deputados/900001-deputada-inventada";

/// The scripts that a browser would run and that aren't files.
fn inline_scripts(html: &str) -> Vec<&str> {
    html.split("<script")
        .skip(1)
        .map(|rest| rest.split_once("</script>").unwrap().0.split_once('>').unwrap())
        .filter(|(attributes, _)| {
            !["src=", "application/json", "application/ld+json"]
                .iter()
                .any(|text| attributes.contains(text))
        })
        .map(|(_, content)| content)
        .collect()
}

fn hash(script: &str) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digest = Sha256::digest(script);
    let mut text = String::new();
    for bytes in digest.chunks(3) {
        let number = bytes
            .iter()
            .chain([&0; 2])
            .take(3)
            .fold(0_usize, |number, byte| number << 8 | usize::from(*byte));
        for index in 0..4 {
            text.push(if index <= bytes.len() {
                char::from(LETTERS[number >> (18 - 6 * index) & 63])
            } else {
                '='
            });
        }
    }

    format!("'sha256-{text}'")
}

fn assert_headers(response: &TestResponse, path: &str) {
    for (name, value) in [
        ("Content-Security-Policy", CONTENT_SECURITY_POLICY),
        ("Cross-Origin-Opener-Policy", "same-origin"),
        ("Permissions-Policy", "camera=(), geolocation=(), microphone=()"),
        ("X-Frame-Options", "DENY"),
        ("X-Content-Type-Options", "nosniff"),
    ] {
        assert_eq!(response.header(name), Some(value), "{name} of {path}");
    }
}

fn assert_secure(response: &TestResponse, path: &str) {
    assert_headers(response, path);
    let html = response.text();
    let scripts = inline_scripts(&html);
    assert!(!scripts.is_empty(), "{path}");
    for script in scripts {
        // When this fails, put the new hash in `page_headers.rs`...
        assert!(
            CONTENT_SECURITY_POLICY.contains(&hash(script)),
            "{path} has a script whose hash is {}",
            hash(script)
        );
    }
    assert!(!html.contains("<style"), "{path}");
}

#[laravel::test(app = without_vite_server)]
async fn every_page_says_what_it_may_load(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &Registry::default(), &[expense(ANA, "2023-05", "1000.00", &[])]).await;

    for (path, status) in [
        ("/", 200),
        ("/metodologia", 200),
        ("/ranking", 200),
        ("/comparar", 200),
        (ANA_PAGE, 200),
        ("/deputados/900001-deputada-inventada/despesas", 200),
        ("/deputados/900001-deputada-inventada/compartilhar", 200),
        ("/fornecedores/12345678000195", 200),
        ("/nada", 404),
        ("/deputados/1-ninguem", 404),
    ] {
        let response = app.get(path).await;
        response.assert_status(status);
        assert_secure(&response, path);
    }
    let response = app.post("/").header("Accept", "text/html").await;
    response.assert_status(405);
    assert_secure(&response, "POST /");

    Ok(())
}

#[laravel::test(app = without_vite_server)]
async fn a_page_without_data_is_protected_too(app: Application) {
    let response = app.get("/").await;
    response.assert_status(503);
    assert_secure(&response, "/");
}

#[tokio::test]
async fn pages_from_the_cache_have_the_same_headers() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().create();
    app.scope(async || publish_empty().await).await;

    for outcome in ["MISS", "HIT"] {
        let response = app.get("/ranking").await;
        response.assert_ok().assert_header("X-Page-Cache", outcome);
        assert_eq!(
            response.header("Content-Security-Policy"),
            Some(CONTENT_SECURITY_POLICY)
        );
    }
}

#[test]
fn scripts_are_never_open() {
    let directives: Vec<_> = CONTENT_SECURITY_POLICY.split("; ").collect();
    let open: Vec<_> = directives
        .iter()
        .filter(|directive| directive.contains("unsafe") || directive.contains('*'))
        .collect();

    assert_eq!(open, [&"style-src-attr 'unsafe-inline'"]);
    assert_eq!(hash("abc"), "'sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0='");
}
