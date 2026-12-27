#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

const DAVI: i32 = CARLA + 1;
const ELIS: i32 = CARLA + 2;

/// Ana used some of the quota of São Paulo, and Bruno more than the whole one of Acre. Carla left after
/// 89 days, with credits only. Davi entered in months that aren't settled, and Elis only in 2024.
async fn publish_five(app: &Application) {
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(BRUNO, "Bruno Quimera", "AC", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Quimera",
                "SP",
                &[(FEBRUARY, "Exercício", "AAA"), ("2023-04-30T12:00", "Licença", "AAA")],
            ),
        ),
        (
            DAVI,
            deputy(DAVI, "Davi Quimera", "RJ", &[("2024-10-01T12:00", "Exercício", "BBB")]),
        ),
        (
            ELIS,
            deputy(ELIS, "Elis Quimera", "RJ", &[("2024-02-01T12:00", "Exercício", "BBB")]),
        ),
    ]);
    let expenses = [
        expense(ANA, "2023-05", "300.00", &[]),
        expense(ANA, "2023-05", "60.00", &[("numSubCota", "996")]),
        expense(ANA, "2023-05", "40.00", &[("numSubCota", "999")]),
        expense(BRUNO, "2023-05", "600000.00", &[]),
        expense(CARLA, "2023-03", "-10.00", &[]),
    ];
    publish(app, &registry, &expenses).await;
}

#[laravel::test]
async fn the_choices_are_read_from_the_address(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_five(&app).await;

    for (query, url, count) in [
        ("", "/comparar", 0),
        ("?ids=", "/comparar", 0),
        ("?ids=900001", "/comparar?ids=900001", 1),
        ("?ids=900002,900001", "/comparar?ids=900002,900001", 2),
        ("?ids=900002%2C900001", "/comparar?ids=900002,900001", 2),
        ("?ids=900001,900002,900003", "/comparar?ids=900001,900002,900003", 3),
        (
            "?ids=900001,900002,900003,900004",
            "/comparar?ids=900001,900002,900003",
            3,
        ),
        // Repeated, unknown and malformed ones don't take anyone's place.
        (
            "?ids=900001,900001,1,x,-5,%2B900002,,900003,900002",
            "/comparar?ids=900001,900003,900002",
            3,
        ),
        ("?ids=99999999999999999999", "/comparar", 0),
        ("?periodo=2023&ids=900001&a=b", "/comparar?ids=900001", 1),
        ("?periodo=57&ids=900001", "/comparar?ids=900001&periodo=57", 1),
        ("?ids=900001&busca=x", "/comparar?ids=900001", 1),
        (
            "?ids=900001,900002,900003&busca=davi",
            "/comparar?ids=900001,900002,900003",
            3,
        ),
    ] {
        app.get(format!("/comparar{query}"))
            .await
            .assert_ok()
            .assert_header("X-Robots-Tag", "noindex")
            .assert_header_missing("X-Page-Cache")
            .assert_inertia()
            .component("Comparison")
            .url(url)
            .has_count("deputies", count)
            .satisfies("shareUrl", |share: String| {
                share.starts_with("http") && share.ends_with(url)
            });
    }

    Ok(())
}

#[laravel::test]
async fn each_deputy_has_the_same_numbers_as_in_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_five(&app).await;

    app.get("/comparar?ids=900002,900001")
        .await
        .assert_inertia()
        // In the order they were chosen, and never by the amount.
        .equals("deputies.0.name", "Bruno Quimera")
        .equals("deputies.0.state", "Acre")
        .equals("deputies.0.removeUrl", "/comparar?ids=900001")
        .equals("deputies.1.name", "Ana Quimera")
        .equals("deputies.1.url", "/deputados/900001-ana-quimera")
        .equals("deputies.1.usage.usedCents", 40_000)
        .equals("deputies.1.usage.exerciseDays", 334)
        .equals("categories.0", "Passagens aéreas")
        .equals(
            "deputies.1.usage.categories.0",
            json!({
                "usedCents": 10_000,
                "share": 250,
                "url": "/deputados/900001-ana-quimera/despesas?periodo=2023&despesa=passagens-e-missao",
            }),
        )
        .equals("deputies.1.usage.categories.1.usedCents", 0)
        .equals("deputies.1.usage.categories.1.share", 0)
        .has_count("deputies.1.usage.categories", 6);
    for (index, profile) in ["900002-bruno-quimera", "900001-ana-quimera"].into_iter().enumerate() {
        let page = app.get(format!("/deputados/{profile}")).await;
        let comparison = app.get("/comparar?ids=900002,900001").await;
        for measure in ["share", "usedCents", "averageCents", "baseQuotaCents"] {
            page.assert_inertia()
                .satisfies(&format!("usage.{measure}"), |expected: Value| {
                    comparison
                        .assert_inertia()
                        .equals(&format!("deputies.{index}.usage.{measure}"), expected);
                    true
                });
        }
    }
    let mut categories: Vec<Value> = Vec::new();
    app.get("/comparar?ids=900001,900002").await.assert_inertia().satisfies(
        "deputies.0.usage.categories",
        |found: Vec<Value>| {
            categories = found;
            true
        },
    );
    for category in categories {
        app.get(category["url"].as_str().unwrap())
            .await
            .assert_ok()
            .assert_inertia()
            .equals("settledCents", category["usedCents"].clone());
    }
    app.get("/deputados/900001-ana-quimera?periodo=57")
        .await
        .assert_inertia()
        .equals("compareUrl", "/comparar?ids=900001&periodo=57");

    Ok(())
}

#[laravel::test]
async fn who_has_no_share_says_why(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_five(&app).await;

    app.get("/comparar?ids=900001,900003,900005")
        .await
        .assert_inertia()
        .equals("periodDays", 334)
        .equals("deputies.1.status", "settled")
        .equals("deputies.1.usage.exerciseDays", 89)
        .equals("deputies.1.usage.usedCents", -1000)
        .equals("deputies.1.usage.categories.4.usedCents", -1000)
        .equals("deputies.1.usage.categories.4.share", json!(null))
        .equals("deputies.2.status", "absent")
        .equals("deputies.2.state", "Rio de Janeiro")
        .equals("deputies.2.party", "BBB")
        .equals("deputies.2.usage", json!(null))
        .equals("deputies.2.url", "/deputados/900005-elis-quimera?periodo=2023");
    app.get("/comparar?ids=900004,900005&periodo=2024")
        .await
        .assert_inertia()
        .equals("deputies.0.status", "unsettled")
        .equals("deputies.0.usage", json!(null))
        .equals("deputies.1.status", "settled");
    for url in [
        "/deputados/900005-elis-quimera?periodo=2023",
        "/deputados/900004-davi-quimera",
    ] {
        app.get(url).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn whoever_was_chosen_is_not_offered_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_five(&app).await;

    app.get("/comparar?ids=900001&busca=quimera&periodo=57")
        .await
        .assert_inertia()
        .url("/comparar?ids=900001&periodo=57&busca=quimera")
        .equals("otherFields", json!([["ids", "900001"], ["periodo", "57"]]))
        .equals("results.count", 4)
        .equals("results.deputies.0.name", "Bruno Quimera")
        .equals("results.deputies.0.url", "/comparar?ids=900001,900002&periodo=57")
        .satisfies("period.periods", |choices: Vec<Value>| {
            choices[1]["url"] == "/comparar?ids=900001"
        });

    Ok(())
}
