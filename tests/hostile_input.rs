#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/site.rs"]
mod site;
mod support;

use std::fs;

use chamber::Registry;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;
use site::{ANA, expense, publish};
use support::{FakeSsr, without_vite_server};

const ANA_PAGE: &str = "/deputados/900001-deputada-inventada";
const SUPPLIER_PAGE: &str = "/fornecedores/12345678000195";
const FORGED: [(&str, &str); 4] = [
    ("X-Forwarded-Host", "evil.example"),
    ("X-Forwarded-Proto", "https"),
    ("X-Forwarded-Prefix", "/evil.example"),
    ("Forwarded", "host=evil.example"),
];

/// What each page reads from its address.
const PARAMETERS: [(&str, &[&str]); 13] = [
    ("/", &["busca"]),
    (
        "/ranking",
        &[
            "periodo", "de", "ate", "ordem", "sentido", "uf", "partido", "despesa", "nome", "pagina",
        ],
    ),
    ("/comparar", &["ids", "periodo", "busca"]),
    ("/metodologia", &["qualquer"]),
    ("/conectar-ia", &["qualquer"]),
    ("/sitemap.xml", &["qualquer"]),
    ("/robots.txt", &["qualquer"]),
    ("/.well-known/security.txt", &["qualquer"]),
    (ANA_PAGE, &["periodo"]),
    (
        "/deputados/900001-deputada-inventada/despesas",
        &["periodo", "de", "ate", "mes", "despesa", "fornecedor", "pagina"],
    ),
    ("/deputados/900001-deputada-inventada/compartilhar", &["periodo"]),
    (SUPPLIER_PAGE, &["periodo", "pagina"]),
    // This one redirects, and keeps the valid parameters...
    (
        "/deputados/900001-outro-nome/despesas",
        &["periodo", "fornecedor", "pagina"],
    ),
];

/// What each tool of the MCP server reads.
const TOOLS: &[(&str, &[&str])] = &[
    ("buscar_deputados", &["nome", "uf", "partido"]),
    (
        "ranking",
        &[
            "periodo",
            "de",
            "ate",
            "medida",
            "sentido",
            "despesa",
            "uf",
            "partido",
            "quantidade",
        ],
    ),
    ("uso_do_deputado", &["id", "periodo", "de", "despesa"]),
    ("comparar_deputados", &["ids", "periodo", "despesa"]),
    ("despesas_do_deputado", &["id", "periodo", "de", "despesa", "pagina"]),
    ("total_geral", &["periodo", "ate", "despesa"]),
    ("buscar_fornecedores", &["nome_ou_cnpj"]),
    ("fornecedor", &["cnpj", "periodo"]),
    ("metodologia", &["assunto"]),
];

const ROUTES: [&str; 13] = [
    "/{}",
    "/deputados/{}",
    "/deputados/900001{}",
    "/deputados/{}/despesas",
    "/deputados/{}/compartilhar",
    "/fornecedores/{}",
    "/fornecedores/{}/{}",
    "/cartoes/{}/site.png",
    "/cartoes/{}/900001/2023/retrato.png",
    "/cartoes/x/{}/2023/retrato.png",
    "/cartoes/x/900001/{}/retrato.png",
    "/cartoes/x/900001/2023/{}",
    "/cartoes/x/900001/2023/{}.png",
];

const RAW: [&str; 24] = [
    "//evil.example",
    "//evil.example/",
    "///evil.example/",
    "//evil.example/deputados/900001-x",
    "//evil.example/%2e%2e",
    "/%2f%2fevil.example/",
    "/%5cevil.example/",
    // A folder of `public`, which the file server redirects to the same address with a slash...
    "//build",
    "//build/assets",
    "/build",
    "/../../etc/passwd",
    "/build/../../.env",
    "/build/%2e%2e/%2e%2e/.env",
    "/..%2f..%2f.env",
    "/%2e%2e%5c.env",
    "/.env",
    "/%",
    "/%zz",
    "/ranking?%",
    "/ranking?&&==",
    "/ranking?periodo=2023&periodo=2024",
    "/ranking?periodo[]=2023",
    "/ranking?partido[a]=b",
    "/comparar?ids=900001,900001,900001,900001,,,-1,0",
];

fn hostile_values() -> Vec<Vec<u8>> {
    let mut values: Vec<Vec<u8>> = [
        "' OR 1=1; DROP TABLE deputies;--",
        "1 UNION SELECT NULL, version()--",
        "<img src=x onerror=alert(1)>",
        "\"><svg onload=alert(1)>",
        "</script><script>alert(1)</script>",
        "<!--<script>",
        "a\0b",
        "99999999999999999999999",
        "18446744073709551615",
        "2147483648",
        "-1",
        "-99999999999999999999",
        "../../../../etc/passwd",
        "//evil.example",
        "a\r\nLocation: http://evil.example",
        "\u{2028}\u{202e}\u{feff}",
    ]
    .map(|text| text.as_bytes().to_vec())
    .into();
    values.extend(["a", "9"].map(|text| text.repeat(6000).into_bytes()));
    values.push(vec![0xff, 0xfe]);

    values
}

fn encoded(value: &[u8]) -> String {
    value
        .iter()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                char::from(*byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn addresses() -> Vec<String> {
    let mut addresses: Vec<String> = RAW.map(Into::into).into();
    for value in hostile_values() {
        let value = encoded(&value);
        addresses.extend(ROUTES.map(|route| route.replace("{}", &value)));
        for (page, names) in PARAMETERS {
            addresses.extend(names.iter().map(|name| format!("{page}?{name}={value}")));
        }
    }

    addresses
}

fn assert_harmless(response: &TestResponse, address: &str) {
    let address = address.get(..120).unwrap_or(address);
    let status = response.status().as_u16();
    assert!((200..500).contains(&status), "{status} of {address}");

    for name in ["Location", "X-Inertia-Location"] {
        if let Some(target) = response.header(name) {
            let path = target.strip_prefix("http://localhost").unwrap_or(target);
            let stays = path.starts_with('/') && !path[1..].starts_with(['/', '\\']);
            assert!(stays && !path.contains("evil"), "{address} leads to {target}");
        }
    }

    let is_page = response
        .header("Content-Type")
        .is_some_and(|kind| kind.starts_with("text/html"));
    if response
        .header("Content-Type")
        .is_some_and(|kind| kind.starts_with("image/"))
    {
        return;
    }
    let body = response.text();
    for secret in [
        "SQLSTATE",
        "syntax error",
        "panicked",
        ".rs:",
        "postgres",
        "root:",
        "DATABASE_URL",
    ] {
        assert!(!body.contains(secret), "{address} shows {secret}");
    }
    if is_page {
        for element in ["<img src=x", "<svg onload", "<script>alert", "<!--<script>"] {
            assert!(!body.contains(element), "{address} has {element}");
        }
    }
}

async fn publish_one_expense(app: &Application) {
    publish(app, &Registry::default(), &[expense(ANA, "2023-05", "1000.00", &[])]).await;
}

/// What the questions read, by each of the two ways to send them. The AI is never reached.
#[laravel::test(app = asking)]
async fn no_question_breaks_the_page_or_leaves_the_site(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_one_expense(&app).await;
    // The clock never moves back a refused visitor, so each question comes from another network.
    let mut network = 0_u16;
    let mut send = |kind: &str, body: Vec<u8>| {
        network += 1;
        let [high, low] = network.to_be_bytes();

        app.post("/perguntar")
            .with_ip([198, 18, high, low])
            .header("Origin", "http://localhost")
            .header("Content-Type", kind)
            .body(body)
    };

    let tools = [
        (
            "ranking",
            &["periodo", "de", "ate", "medida", "sentido", "despesa", "uf", "partido"][..],
        ),
        ("deputado", &["nome", "id", "periodo", "despesa"]),
        ("comparar", &["nomes", "ids", "periodo"]),
        ("total", &["periodo", "de", "despesa"]),
        ("fornecedor", &["fornecedor", "periodo", "ate"]),
        ("explicar", &["assunto"]),
        ("falta_informacao", &["o_que"]),
        ("nao_responde", &["motivo"]),
    ];
    for value in hostile_values() {
        for field in ["pergunta", "exemplo", "outro"] {
            let body = format!("{field}={}", encoded(&value)).into_bytes();
            assert_harmless(&send("application/x-www-form-urlencoded", body).await, "/perguntar");
        }
        assert_harmless(&send("application/json", value.clone()).await, "/perguntar");
        assert_harmless(&send("text/plain", value.clone()).await, "/perguntar");
        let value = String::from_utf8_lossy(&value).into_owned();
        let mut bodies = vec![json!({"pergunta": value, "anterior": {"ferramenta": value}})];
        for (tool, fields) in tools {
            for field in fields {
                for value in [
                    json!(value),
                    json!([value]),
                    json!({"a": value}),
                    json!(-1),
                    json!(null),
                ] {
                    let mut interpretation = json!({"ferramenta": tool});
                    interpretation[*field] = value;
                    bodies.push(json!({"interpretacao": interpretation}));
                }
            }
        }
        for body in bodies {
            assert_harmless(
                &send("application/json", body.to_string().into_bytes()).await,
                "/perguntar",
            );
        }
    }

    Ok(())
}

fn asking() -> Application {
    support::without_vite_server_and(&[("ASK_MODE", "on")])
}

fn with_public_folder() -> Application {
    let app = without_vite_server();
    fs::create_dir_all(app.config().app.public_path("build/assets")).unwrap();

    app
}

#[laravel::test(app = with_public_folder)]
async fn no_address_breaks_a_page_or_leaves_the_site(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_one_expense(&app).await;

    let page = app.get("/").header("X-Inertia", "true").await;
    let version = page.header("X-Inertia-Version").unwrap_or_default().to_owned();
    for address in addresses() {
        assert_harmless(&app.get(&address).await, &address);

        let response = app
            .get(&address)
            .header("X-Inertia", "true")
            .header("X-Inertia-Version", &version)
            .await;
        assert_harmless(&response, &address);
    }

    app.get(ANA_PAGE).await.assert_ok();

    Ok(())
}

#[laravel::test(app = with_public_folder)]
async fn addresses_that_no_page_has_are_refused(app: Application) {
    for address in [
        "//build",
        "//evil.example",
        "/ranking?nome=joão",
        &format!("/{}", "a".repeat(255)),
    ] {
        app.get(address).await.assert_status(400);
    }
    app.get("/ranking?nome=jo%C3%A3o").await.assert_status(503);
    app.get(format!("/{}", "a".repeat(254))).await.assert_not_found();
}

/// The cloud's proxy is trusted, so its headers are read.
#[tokio::test]
async fn a_hostile_address_or_a_forged_host_never_enters_the_cache() {
    let ssr = FakeSsr::start().await;
    let app = ssr
        .app()
        .with_env("CACHE_STORE", "database")
        .with_env("LARAVEL_CLOUD", "true")
        .create();
    let _disk = app.scope(async || storage::fake("local")).await.unwrap();
    app.scope(async || publish_one_expense(&app).await).await;

    let forge = async |address: &str| {
        let mut request = app.get(address);
        for (name, value) in FORGED {
            request = request.header(name, value);
        }

        request.await
    };
    for page in [
        "/",
        "/metodologia",
        "/conectar-ia",
        "/ranking",
        ANA_PAGE,
        "/deputados/900001-outro-nome",
    ] {
        for outcome in ["MISS", "HIT"] {
            let response = forge(page).await;
            assert!(!response.text().contains("evil"), "{page}");
            assert!(
                !response
                    .header("Location")
                    .is_some_and(|target| target.contains("evil"))
            );
            if response.status().is_success() {
                response.assert_header("X-Page-Cache", outcome);
            }
        }
    }
    let before = cached_pages(&app).await;
    assert_eq!(before.len(), 5);

    for value in ["<script>", "a\0b", "-1", "//evil.example", &"a".repeat(6000)] {
        let value = encoded(value.as_bytes());
        for (page, names) in PARAMETERS {
            for name in names {
                let response = forge(&format!("{page}?{name}={value}")).await;
                assert_ne!(response.header("X-Page-Cache"), Some("BYPASS"), "{page} {name}");
            }
        }
    }
    assert_eq!(cached_pages(&app).await, before);
}

async fn cached_pages(app: &Application) -> Vec<(String,)> {
    app.scope(async || {
        laravel::db::query!("SELECT key FROM cache WHERE key LIKE '%html:%' ORDER BY key")
            .select_as()
            .await
            .unwrap()
    })
    .await
}

#[laravel::test]
async fn hostile_values_break_no_tool(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &Registry::default(), &[expense(ANA, "2023-05", "10.00", &[])]).await;

    for (tool, fields) in TOOLS {
        for value in hostile_values() {
            let text = String::from_utf8_lossy(&value).into_owned();
            let number = text.parse::<i64>().map_or(json!(text), Into::into);
            for field in *fields {
                for value in [
                    json!(text),
                    number.clone(),
                    json!([number]),
                    json!({"a": text}),
                    json!(null),
                ] {
                    let mut arguments = json!({field.to_owned(): value});
                    if *tool == "despesas_do_deputado" && *field != "id" {
                        arguments["id"] = ANA.into();
                    }
                    let answer = mcp::call(&app, tool, &arguments).await;

                    assert_eq!(answer.status().as_u16(), 200, "{tool}.{field}");
                    let answer = answer.text();
                    for inside in ["SELECT ", "SQL:", "src/", "panicked", "Não foi possível responder"] {
                        assert!(!answer.contains(inside), "{inside} in {tool}.{field}");
                    }
                }
            }
        }
    }

    Ok(())
}
