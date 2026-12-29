#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;
mod support;

use app::services::build::Build;
use app::services::card::image::{Images, MAX_DRAWINGS};
use app::services::ingestion::runs::RunStatus;
use app::services::site::profile::{NoCard, Record};
use app::services::site::sharing::Site;
use app::services::site::version;
use chamber::{Registry, Row};
use cota_core::card::{Card, Format};
use cota_core::timeline::Period;
use laravel::storage;
use laravel::testing::prelude::*;
use resvg::tiny_skia::Pixmap;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, ingest, publish, registry};
use support::FakeSsr;

const DIOGO: i32 = CARLA + 1;
/// Someone of the default registry, always in office and without any expense.
const ANYONE: i32 = CARLA + 3;
const FOREVER: &str = "public, max-age=31536000, immutable";

fn with_address() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://cota.example")
        .create()
}

/// Ana was always in office. Bruno was for 38 days of 2023, and passed his quota. Carla is only
/// since October 2024, whose month isn't settled. Diogo's credits of 2024 were larger than his expenses.
fn people() -> Registry {
    registry(&[
        (
            ANA,
            deputy(ANA, "Ána d'Inventada", "SP", &[(FEBRUARY, "Exercício", "AAA")]),
        ),
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Inventado",
                "BA",
                &[(FEBRUARY, "Exercício", "AAA"), ("2023-03-10T10:00", "Licença", "AAA")],
            ),
        ),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Inventada",
                "AC",
                &[("2024-10-01T10:00", "Exercício", "AAA")],
            ),
        ),
        (
            DIOGO,
            deputy(DIOGO, "Diogo Inventado", "AC", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
    ])
}

fn expenses() -> Vec<Row> {
    vec![
        expense(ANA, "2023-05", "300000.00", &[]),
        expense(ANA, "2024-05", "1000.00", &[]),
        expense(BRUNO, "2023-02", "90000.00", &[]),
        expense(CARLA, "2024-10", "3.00", &[]),
        expense(DIOGO, "2023-05", "10.00", &[]),
        expense(DIOGO, "2024-05", "-20.00", &[("indTipoDocumento", "3")]),
    ]
}

async fn mark(app: &Application) -> String {
    let build = app.resolve::<Build>().await;

    Site::current().mark(&build, &version::refresh().await.unwrap().unwrap())
}

async fn card(id: i32, period: &str) -> Result<Card, NoCard> {
    let version = version::current().await.unwrap().unwrap();
    let record = Record::find(&version, id).await.unwrap().unwrap();

    record.card(&version, &Site::current(), Period::parse(period).unwrap())
}

#[laravel::test(app = with_address)]
async fn an_image_has_its_own_address_forever(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let mark = mark(&app).await;
    assert_eq!(mark.len(), 12);

    for (path, size, file) in [
        (
            format!("/cartoes/{mark}/{ANA}/2023/cartao.png"),
            (1080, 1350),
            "linceu-parlamentar-ana-dinventada-2023.png",
        ),
        (
            format!("/cartoes/{mark}/{ANA}/57/previa.png"),
            (1200, 630),
            "linceu-parlamentar-ana-dinventada-57.png",
        ),
        (
            format!("/cartoes/{mark}/{ANYONE}/2024/previa.png?fbclid=x"),
            (1200, 630),
            "-2024.png",
        ),
        (
            format!("/cartoes/{mark}/site.png"),
            (1200, 630),
            "linceu-parlamentar-site.png",
        ),
    ] {
        let response = app.get(&path).await;

        response
            .assert_ok()
            .assert_header("Content-Type", "image/png")
            .assert_header("Cache-Control", FOREVER)
            .assert_header_missing("Set-Cookie")
            .assert_header_missing("X-Page-Cache")
            .assert_header_missing("Vary");
        let disposition = response.header("Content-Disposition").unwrap();
        assert!(
            disposition.starts_with("inline; filename=\"linceu-parlamentar-"),
            "{disposition}"
        );
        assert!(disposition.ends_with(&format!("{file}\"")), "{disposition}");
        let image = Pixmap::decode_png(response.bytes()).unwrap();
        assert_eq!((image.width(), image.height()), size, "{path}");
    }

    Ok(())
}

#[laravel::test(app = with_address)]
async fn an_old_address_leads_to_the_current_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let old = mark(&app).await;
    let mut changed = expenses();
    changed.push(expense(ANA, "2023-06", "10.00", &[]));
    let run = ingest(&app, "2024-12-25T09:00:00Z", &people(), &changed).await;
    assert_eq!(run.status, RunStatus::Published);
    let published = mark(&app).await;
    // Another day of verification is in the image too...
    let run = ingest(&app, "2024-12-26T09:00:00Z", &people(), &changed).await;
    assert_eq!(run.status, RunStatus::Unchanged);
    let current = mark(&app).await;
    assert!(old != published && published != current && old != current);

    let marks = [
        old,
        published,
        current.to_uppercase(),
        format!("{current}0"),
        "x".into(),
        "%2E%2E".into(),
        "%C3%A9".into(),
    ];
    for end in ["site.png".to_owned(), format!("{ANA}/2023/previa.png")] {
        let target = format!("/cartoes/{current}/{end}");
        for mark in marks.iter().filter(|mark| **mark != current) {
            let path = format!("/cartoes/{mark}/{end}");
            let response = app.get(&path).await;

            response
                .assert_status(302)
                .assert_header("Cache-Control", "no-store")
                .assert_header_missing("Set-Cookie");
            let location = response.header("Location").unwrap();
            assert!(location.ends_with(&target), "{location}");
            assert!(!location.ends_with(&path), "{path} leads to itself");
        }
        // The current mark is never redirected, however it is written.
        let first = current.as_bytes()[0];
        for mark in [current.clone(), format!("%{first:02X}{}", &current[1..])] {
            app.get(format!("/cartoes/{mark}/{end}")).await.assert_ok();
        }
    }

    Ok(())
}

#[laravel::test(app = with_address)]
async fn what_has_no_card_has_no_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let mark = mark(&app).await;

    assert_eq!(card(CARLA, "2024").await, Err(NoCard::Unsettled));
    assert_eq!(card(CARLA, "2023").await, Err(NoCard::Absent));
    assert_eq!(card(BRUNO, "2024").await, Err(NoCard::Absent));
    assert_eq!(card(DIOGO, "2024").await, Err(NoCard::Credits));
    assert_eq!(card(DIOGO, "57").await, Err(NoCard::Credits));
    assert_eq!(card(DIOGO, "2023").await.unwrap().used_cents, 1000);

    for mark in [mark.as_str(), "antiga"] {
        for end in [
            format!("{CARLA}/2024/cartao.png"),
            format!("{BRUNO}/2024/cartao.png"),
            format!("{DIOGO}/2024/cartao.png"),
            format!("{DIOGO}/2024/previa.png"),
            "1/2023/cartao.png".into(),
            "x/2023/cartao.png".into(),
            format!("0{ANA}/2023/cartao.png"),
            format!("{ANA}-ana/2023/cartao.png"),
            format!("{ANA}/2022/cartao.png"),
            format!("{ANA}/x/cartao.png"),
            format!("{ANA}/2023/site.png"),
            format!("{ANA}/2023/cartao.svg"),
            format!("{ANA}/2023/cartao"),
        ] {
            app.get(format!("/cartoes/{mark}/{end}"))
                .await
                .assert_not_found()
                .assert_header("Cache-Control", "no-store")
                .assert_header_missing("Set-Cookie");
        }
    }

    Ok(())
}

#[laravel::test]
async fn a_card_has_the_numbers_of_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;

    for (id, path, period) in [
        (ANA, "ana-dinventada", "2023"),
        (ANA, "ana-dinventada", "2024"),
        (ANA, "ana-dinventada", "57"),
        (BRUNO, "bruno-inventado", "2023"),
        (BRUNO, "bruno-inventado", "57"),
    ] {
        let card = card(id, period).await.unwrap();
        app.get(format!("/deputados/{id}-{path}?periodo={period}"))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("name", &card.name)
            .equals("party", &card.party)
            .equals("state", &card.state)
            .equals("ofState", &card.of_state)
            .equals("verifiedOn", "2024-12-24")
            .satisfies("usage", |usage: Value| {
                usage["share"] == card.share
                    && usage["usedCents"] == card.used_cents
                    && usage["baseQuotaCents"] == card.base_quota_cents
                    && usage["exerciseDays"] == card.exercise_days
                    && usage["isAboveQuota"] == card.is_above_quota()
            });
    }
    let bruno = card(BRUNO, "2023").await.unwrap();
    assert!(bruno.is_above_quota());
    assert_eq!(bruno.status(), "Dados consolidados. Ficou 38 dias no cargo.");
    assert_eq!(
        card(ANA, "2024").await.unwrap().opening(),
        "De janeiro a agosto de 2024, usou"
    );
    let anyone = card(ANYONE, "2023").await.unwrap();
    assert_eq!((anyone.used_cents, anyone.percentage().as_str()), (0, "0,0%"));

    Ok(())
}

#[laravel::test]
async fn whoever_waits_too_long_may_try_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let mark = mark(&app).await;
    let images = app.resolve::<Images>().await;
    let mut places = Vec::new();
    for _ in 0..MAX_DRAWINGS {
        places.push(images.place().await?);
    }

    app.get(format!("/cartoes/{mark}/site.png"))
        .await
        .assert_status(503)
        .assert_header("Retry-After", "5")
        .assert_header("Cache-Control", "no-store");
    drop(places);
    app.get(format!("/cartoes/{mark}/site.png")).await.assert_ok();

    Ok(())
}

#[laravel::test(app = with_address)]
async fn the_page_to_share_has_the_card_and_the_link_of_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let mark = mark(&app).await;
    let link = format!("https://cota.example{ANA_PAGE}?periodo=2023");
    let message = card(ANA, "2023").await.unwrap().message();

    let page = app.get(format!("{ANA_PAGE}/compartilhar")).await;
    page.assert_ok()
        .assert_header("X-Robots-Tag", "noindex")
        .assert_header_missing("X-Page-Cache")
        .assert_header_missing("Set-Cookie");
    page.assert_inertia()
        .component("Share")
        .url(&format!("{ANA_PAGE}/compartilhar"))
        .equals("name", "Ána d'Inventada")
        .equals("profileUrl", ANA_PAGE)
        .equals("link", &link)
        .equals("reason", Value::Null)
        .equals("card.imageUrl", format!("/cartoes/{mark}/{ANA}/2023/cartao.png"))
        .equals("card.fileName", "linceu-parlamentar-ana-dinventada-2023.png")
        .equals("card.width", 1080)
        .equals("card.height", 1350)
        .equals("card.message", &message)
        .equals("period.periods.0.url", format!("{ANA_PAGE}/compartilhar?periodo=57"))
        .equals("period.periods.1.url", format!("{ANA_PAGE}/compartilhar"))
        .satisfies("card.whatsappUrl", |address: String| {
            let text = address.strip_prefix("https://wa.me/?text=").unwrap();

            decode(text) == format!("{message}\n{link}")
        });
    app.get(format!("/cartoes/{mark}/{ANA}/2023/cartao.png"))
        .await
        .assert_ok()
        .assert_header(
            "Content-Disposition",
            "inline; filename=\"linceu-parlamentar-ana-dinventada-2023.png\"",
        );

    Ok(())
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, end @ ..] = rest {
        if *first == b'%' {
            bytes.push(u8::from_str_radix(std::str::from_utf8(&end[..2]).unwrap(), 16).unwrap());
            rest = &end[2..];
        } else {
            bytes.push(*first);
            rest = end;
        }
    }

    String::from_utf8(bytes).unwrap()
}

#[laravel::test]
async fn the_profile_leads_to_the_page_only_when_there_is_a_card(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;

    for (path, end) in [
        (ANA_PAGE.to_owned(), Some("")),
        (format!("{ANA_PAGE}?periodo=2024"), Some("?periodo=2024")),
        (format!("/deputados/{CARLA}-carla-inventada?periodo=2024"), None),
        (format!("/deputados/{BRUNO}-bruno-inventado?periodo=2024"), None),
        (format!("/deputados/{DIOGO}-diogo-inventado?periodo=2024"), None),
    ] {
        let expected = end.map(|end| format!("{ANA_PAGE}/compartilhar{end}"));
        app.get(&path).await.assert_inertia().equals("sharingUrl", expected);
    }

    Ok(())
}

#[laravel::test(app = with_address)]
async fn the_page_to_share_follows_the_rules_of_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;

    let response = app.get("/deputados/900001-outro/compartilhar?periodo=2024").await;
    response.assert_status(301);
    assert!(
        response
            .header("Location")
            .unwrap()
            .ends_with(&format!("{ANA_PAGE}/compartilhar?periodo=2024"))
    );
    app.get("/deputados/1-x/compartilhar").await.assert_not_found();
    app.get(format!("{ANA_PAGE}/compartilhar?periodo=1999"))
        .await
        .assert_inertia()
        .equals("period.label", "2023");

    for (address, reason) in [
        (
            format!("{CARLA}-carla-inventada/compartilhar?periodo=2024"),
            "unsettled",
        ),
        (format!("{CARLA}-carla-inventada/compartilhar?periodo=2023"), "absent"),
        (format!("{DIOGO}-diogo-inventado/compartilhar?periodo=2024"), "credits"),
    ] {
        app.get(format!("/deputados/{address}"))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("card", Value::Null)
            .equals("reason", reason)
            .satisfies("link", |link: String| link.contains("?periodo="));
    }

    Ok(())
}

const ANA_PAGE: &str = "/deputados/900001-ana-dinventada";

/// The contents of the metadata with a name, only in the `<head>` that arrives with the page.
fn metadata(html: &str, name: &str) -> Vec<String> {
    let head = html.split_once("</head>").unwrap().0;

    head.split("<meta ")
        .skip(1)
        .filter_map(|tag| tag.split_once('>'))
        .filter(|(tag, _)| tag.contains(&format!("=\"{name}\"")))
        .map(|(tag, _)| unescape(tag.split_once("content=\"").unwrap().1.split_once('"').unwrap().0))
        .collect()
}

fn canonical(html: &str) -> String {
    let head = html.split_once("</head>").unwrap().0;
    let links: Vec<_> = head
        .split("<link ")
        .filter(|tag| tag.contains("rel=\"canonical\""))
        .collect();
    assert_eq!(links.len(), 1);

    unescape(links[0].split_once("href=\"").unwrap().1.split_once('"').unwrap().0)
}

fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&amp;", "&")
}

#[tokio::test]
async fn a_link_has_its_preview_before_any_script_runs() {
    let ssr = FakeSsr::start().await;
    let app = ssr.app().with_env("APP_URL", "https://cota.example").create();
    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        publish(&app, &people(), &expenses()).await;
        let mark = mark(&app).await;

        for (period, when) in [("2024", "em 2024"), ("57", "de 2023 a 2024")] {
            let card = card(ANA, period).await.unwrap();
            let path = format!("{ANA_PAGE}?periodo={period}");
            let title = format!("Ána d'Inventada: uso da cota parlamentar {when}");
            for outcome in ["MISS", "HIT"] {
                let page = app
                    .get(format!("{path}&fbclid=abc"))
                    .header("Host", "outro.example")
                    .await;
                page.assert_ok()
                    .assert_header("X-Page-Cache", outcome)
                    .assert_dont_see("outro.example")
                    .assert_dont_see("fbclid");
                let html = &page.text();

                for (name, content) in [
                    ("description", card.description()),
                    ("og:title", title.clone()),
                    ("og:description", card.description()),
                    ("og:url", format!("https://cota.example{path}")),
                    ("og:site_name", "Linceu Parlamentar".into()),
                    ("og:locale", "pt_BR".into()),
                    ("og:type", "website".into()),
                    (
                        "og:image",
                        format!("https://cota.example/cartoes/{mark}/{ANA}/{period}/previa.png"),
                    ),
                    ("og:image:type", "image/png".into()),
                    ("og:image:width", "1200".into()),
                    ("og:image:height", "630".into()),
                    ("og:image:alt", card.alternative_text(Format::Preview)),
                    ("twitter:card", "summary_large_image".into()),
                ] {
                    assert_eq!(metadata(html, name), [content], "{name} of {path}, {outcome}");
                }
                assert_eq!(canonical(html), format!("https://cota.example{path}"));
            }

            let image = metadata(&app.get(&path).await.text(), "og:image").remove(0);
            app.get(image.strip_prefix("https://cota.example").unwrap())
                .await
                .assert_ok()
                .assert_header("Content-Type", "image/png");
        }
    })
    .await;
}

#[laravel::test(app = with_address)]
async fn the_address_to_share_has_the_default_period_too(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;

    for path in [ANA_PAGE.to_owned(), format!("{ANA_PAGE}?periodo=2023")] {
        let page = app.get(path).await;
        assert_eq!(
            metadata(&page.text(), "og:url"),
            [format!("https://cota.example{ANA_PAGE}?periodo=2023")]
        );
        assert_eq!(canonical(&page.text()), format!("https://cota.example{ANA_PAGE}"));
    }

    Ok(())
}

#[laravel::test(app = with_address)]
async fn pages_without_a_card_have_the_image_of_the_site(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;
    let image = format!("https://cota.example/cartoes/{}/site.png", mark(&app).await);

    for (path, title) in [
        ("/".to_owned(), "Linceu Parlamentar"),
        ("/metodologia".into(), "Como fazemos as contas"),
        ("/ranking?periodo=2024".into(), "Ranking da cota parlamentar"),
        (format!("/comparar?deputados={ANA}"), "Comparar deputados"),
        (format!("{ANA_PAGE}/despesas"), "Despesas de Ána d'Inventada"),
        ("/fornecedores/12345678000195".into(), "FORNECEDOR INVENTADO LTDA"),
        (
            format!("/deputados/{CARLA}-carla-inventada?periodo=2024"),
            "Carla Inventada: uso da cota parlamentar em 2024",
        ),
        (
            format!("/deputados/{DIOGO}-diogo-inventado?periodo=2024"),
            "Diogo Inventado: uso da cota parlamentar em 2024",
        ),
    ] {
        let page = app.get(&path).await;
        page.assert_ok();
        let html = &page.text();
        assert_eq!(metadata(html, "og:title"), [title], "{path}");
        assert_eq!(metadata(html, "og:image"), [image.as_str()], "{path}");
        assert_eq!(
            metadata(html, "og:image:alt"),
            [
                "Linceu Parlamentar. Veja como cada deputado federal usa a cota parlamentar. Dados oficiais da Câmara, com a mesma regra para todos. cota.example"
            ]
        );
        assert_eq!(metadata(html, "og:description"), metadata(html, "description"));
        assert_eq!(metadata(html, "og:url").len(), 1);
        assert!(canonical(html).starts_with("https://cota.example/"), "{path}");
    }

    Ok(())
}

/// The structured data of a type, only in the `<head>` that arrives with the page.
fn structured(html: &str, kind: &str) -> Vec<Value> {
    let head = html.split_once("</head>").unwrap().0;

    head.split("<script")
        .skip(1)
        .filter_map(|script| script.split_once("</script>").unwrap().0.split_once('>'))
        .filter(|(attributes, _)| attributes.contains("application/ld+json"))
        .map(|(_, content)| serde_json::from_str::<Value>(content).unwrap())
        .filter(|data| data["@type"] == kind)
        .collect()
}

#[laravel::test(app = with_address)]
async fn search_engines_read_what_each_page_is(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish(&app, &people(), &expenses()).await;

    let home = app.get("/").await.text();
    let organization = &structured(&home, "Organization")[0];
    assert_eq!(organization["name"], "Linceu Parlamentar");
    assert_eq!(organization["url"], "https://cota.example/");
    assert_eq!(organization["logo"], "https://cota.example/apple-touch-icon.png");
    let website = &structured(&home, "WebSite")[0];
    assert_eq!(website["publisher"]["@type"], "Organization");

    for path in ["/", "/metodologia", "/ranking", ANA_PAGE] {
        let html = app.get(path).await.text();
        let pages = structured(&html, "WebPage");
        assert_eq!(pages.len(), 1, "{path}");
        assert_eq!(pages[0]["url"], canonical(&html), "{path}");
        assert_eq!(pages[0]["description"], metadata(&html, "description")[0], "{path}");
        assert_eq!(pages[0]["isPartOf"]["name"], "Linceu Parlamentar", "{path}");
        assert_eq!(
            structured(&html, "Person").len(),
            usize::from(path == ANA_PAGE),
            "{path}"
        );
    }

    let person = &structured(&app.get(ANA_PAGE).await.text(), "Person")[0];
    assert_eq!(person["name"], "Ána d'Inventada");
    assert_eq!(person["url"], format!("https://cota.example{ANA_PAGE}"));
    assert_eq!(
        person["sameAs"],
        serde_json::json!([format!("https://www.camara.leg.br/deputados/{ANA}")])
    );

    Ok(())
}
