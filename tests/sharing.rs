#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::build::Build;
use app::services::card::image::{Images, MAX_DRAWINGS};
use app::services::ingestion::runs::RunStatus;
use app::services::site::profile::{NoCard, Record};
use app::services::site::sharing::Site;
use app::services::site::version;
use chamber::{Registry, Row};
use cota_core::card::Card;
use cota_core::timeline::Period;
use laravel::storage;
use laravel::testing::prelude::*;
use resvg::tiny_skia::Pixmap;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, ingest, publish, registry};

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
            "cota-aberta-ana-dinventada-2023.png",
        ),
        (
            format!("/cartoes/{mark}/{ANA}/57/previa.png"),
            (1200, 630),
            "cota-aberta-ana-dinventada-57.png",
        ),
        (
            format!("/cartoes/{mark}/{ANYONE}/2024/previa.png?fbclid=x"),
            (1200, 630),
            "-2024.png",
        ),
        (format!("/cartoes/{mark}/site.png"), (1200, 630), "cota-aberta-site.png"),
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
            disposition.starts_with("inline; filename=\"cota-aberta-"),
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
