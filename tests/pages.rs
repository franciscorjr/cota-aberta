#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;
mod support;

use std::collections::BTreeSet;

use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    support::publish_empty().await;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("verifiedOn", "2026-12-24");
}

#[laravel::test]
async fn the_theme_is_chosen_before_the_first_paint(app: Application) {
    support::publish_empty().await;
    let page = app.get("/").await;
    let html = page.text();
    let script = html.find("localStorage.getItem(\"cota-tema\")").unwrap();

    // The server never knows the theme, and no style or script may come before it is chosen.
    assert!(!html.contains("data-theme"));
    assert_eq!(html[..script].matches("<script").count(), 1);
    assert!(!html[..script].contains("stylesheet"));
}

#[laravel::test]
async fn the_page_has_the_icons_of_the_site(app: Application) {
    support::publish_empty().await;
    let page = app.get("/").await;

    for (icon, kind) in [
        ("favicon.ico", "image/x-icon"),
        ("favicon.svg", "image/svg+xml"),
        ("apple-touch-icon.png", "image/png"),
    ] {
        assert!(page.text().contains(&format!("href=\"/{icon}\"")), "{icon}");
        app.get(format!("/{icon}"))
            .await
            .assert_ok()
            .assert_header("Content-Type", kind);
    }
}

/// Ana used exactly the base quota of São Paulo in 2023, Bruno 0.1% more and Carla nothing. The other
/// deputies of the registry have small amounts.
async fn publish_three(app: &Application) {
    let registry = registry(&[
        (
            ANA,
            deputy(ANA, "Ana Inventada", "SP", &[(FEBRUARY, "Exercício", "AAA")]),
        ),
        (
            BRUNO,
            deputy(BRUNO, "Bruno Inventado", "SP", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
        (
            CARLA,
            deputy(CARLA, "Carla Inventada", "AC", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
    ]);
    publish(
        app,
        &registry,
        &[
            expense(ANA, "2023-05", "471210.63", &[]),
            expense(BRUNO, "2023-05", "471681.84", &[]),
        ],
    )
    .await;
}

#[laravel::test]
async fn the_ranking_opens_in_the_last_settled_year(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let page = app.get("/ranking").await;
    page.assert_ok()
        .assert_inertia()
        .component("Ranking")
        .equals("period.label", "2023")
        .equals("period.isClosed", true)
        .has_count("period.legislatures", 0)
        .has_count("period.periods", 3)
        .equals("period.periods.0.url", "/ranking?periodo=57")
        .equals("compared", 513)
        .equals("pages", 11)
        .equals("previousUrl", json!(null))
        .equals("nextUrl", "/ranking?pagina=2")
        .has_count("deputies", 50)
        .has_count("states", 28)
        .has_count("expenses", 7)
        // 100.1% shows the notice about roles, and 100.0% doesn't.
        .equals("deputies.0.name", "Bruno Inventado")
        .equals("deputies.0.share", 1001)
        .equals("deputies.0.state", "São Paulo")
        .equals("deputies.0.url", format!("/deputados/{BRUNO}-bruno-inventado"))
        .equals("deputies.1.name", "Ana Inventada")
        .equals("deputies.1.share", 1000);

    app.get("/ranking?periodo=2024&uf=AC&sentido=menor")
        .await
        .assert_inertia()
        .equals("period.isClosed", false)
        .equals("period.settledUntil", json!([2024, 8]))
        .equals("clearUrl", "/ranking?periodo=2024&sentido=menor")
        .equals("deputies.0.name", "Carla Inventada")
        .equals("deputies.0.position", 1)
        .equals(
            "deputies.0.url",
            format!("/deputados/{CARLA}-carla-inventada?periodo=2024"),
        );

    Ok(())
}

#[laravel::test]
async fn every_choice_of_the_ranking_opens_the_same_screen(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let page = app
        .get("/ranking?periodo=57&ordem=media&uf=SP&nome=inventad")
        .await
        .assert_inertia();
    page.url("/ranking?periodo=57&ordem=media&uf=SP&nome=inventad");
    for group in ["directions", "measures", "states", "parties", "expenses"] {
        let mut choices = Vec::new();
        page.satisfies(group, |values: Vec<Value>| {
            choices = values;
            true
        });
        for choice in &choices {
            let url = choice["url"].as_str().unwrap();

            app.get(url)
                .await
                .assert_ok()
                .assert_inertia()
                .url(url)
                .satisfies(group, |values: Vec<Value>| {
                    let mut selected = values.iter().filter(|value| value["selected"] == true);

                    selected.next().map(|value| &value["label"]) == Some(&choice["label"]) && selected.next().is_none()
                });
        }
    }

    Ok(())
}

#[laravel::test]
async fn the_address_of_an_invalid_filter_is_corrected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    for (path, corrected) in [
        ("/ranking?periodo=1999&sentido=lado", "/ranking"),
        ("/ranking?partido=ZZZ&uf=SP", "/ranking?uf=SP"),
        ("/ranking?uf=AC&pagina=9", "/ranking?uf=AC"),
    ] {
        app.get(path).await.assert_ok().assert_inertia().url(corrected);
    }

    Ok(())
}

#[laravel::test]
async fn without_a_version_there_are_no_pages(app: Application) {
    for path in ["/", "/ranking", "/deputados/1-ninguem", "/deputados/1-ninguem/despesas"] {
        app.get(path)
            .await
            .assert_status(503)
            .assert_header_missing("X-Page-Cache");
    }
}

#[laravel::test]
async fn the_ranking_searches_for_a_name(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // Bruno has 89 days in 2023. Carla entered in a month that isn't settled.
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Quimera",
                "SP",
                &[(FEBRUARY, "Exercício", "AAA"), ("2023-04-30T10:00", "Licença", "AAA")],
            ),
        ),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Quimera",
                "AC",
                &[("2024-10-01T10:00", "Exercício", "BBB")],
            ),
        ),
    ]);
    publish(&app, &registry, &[expense(ANA, "2023-05", "100.00", &[])]).await;

    let page = app.get("/ranking?nome=++QUIMERA++&uf=SP&ordem=total").await;
    page.assert_ok()
        .assert_inertia()
        .url("/ranking?ordem=total&uf=SP&nome=QUIMERA")
        .equals("name", "QUIMERA")
        .equals("otherFields", json!([["ordem", "total"], ["uf", "SP"]]))
        .equals("clearUrl", "/ranking?ordem=total")
        .equals("filterCount", 2)
        .equals("isScoped", true)
        .equals("shown", 1)
        .equals("deputies.0.position", 1)
        .equals("minExerciseDays", 90)
        .equals(
            "unranked",
            json!([{
                "name": "Bruno Quimera",
                "days": 89,
                "url": format!("/deputados/{BRUNO}-bruno-quimera"),
            }]),
        )
        .equals(
            "period.periods.0.url",
            "/ranking?periodo=57&ordem=total&uf=SP&nome=QUIMERA",
        )
        .equals(
            "directions.1.url",
            "/ranking?ordem=total&sentido=menor&uf=SP&nome=QUIMERA",
        )
        .equals("states.0.url", "/ranking?ordem=total&nome=QUIMERA");

    app.get("/ranking?periodo=2024&nome=carla")
        .await
        .assert_inertia()
        .equals("shown", 0)
        .equals("unranked.0.name", "Carla Quimera")
        .equals("unranked.0.days", 0)
        .equals("unranked.0.url", format!("/deputados/{CARLA}-carla-quimera"));
    app.get("/ranking?periodo=2024&nome=carla&uf=SP")
        .await
        .assert_inertia()
        .has_count("unranked", 0);
    app.get("/ranking?nome=a")
        .await
        .assert_inertia()
        .url("/ranking")
        .equals("name", "");
    app.get("/ranking?nome=%3Cscript%3Ealert(1)%3C/script%3E")
        .await
        .assert_ok()
        .assert_dont_see("<script>alert")
        .assert_inertia()
        .equals("shown", 0);

    Ok(())
}

#[laravel::test]
async fn only_a_share_above_the_quota_is_explained(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    for (address, share, is_above_quota) in [
        (format!("{ANA}-ana-inventada"), 1000, false),
        (format!("{BRUNO}-bruno-inventado"), 1001, true),
    ] {
        app.get(format!("/deputados/{address}"))
            .await
            .assert_inertia()
            .equals("usage.share", share)
            .equals("usage.isAboveQuota", is_above_quota);
    }

    Ok(())
}

/// Every address inside the site that the page's props have.
fn links(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if text.starts_with('/') => {
            found.insert(text.clone());
        }
        Value::Array(values) => values.iter().for_each(|value| links(value, found)),
        Value::Object(values) => values.values().for_each(|value| links(value, found)),
        _ => {}
    }
}

#[laravel::test]
async fn no_link_of_the_site_is_broken(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let profile = format!("/deputados/{ANA}-ana-inventada");
    let mut found = BTreeSet::new();
    for path in [
        "/ranking?periodo=57".to_owned(),
        "/ranking?uf=AC".to_owned(),
        "/ranking?nome=inventad".to_owned(),
        profile.clone(),
        format!("{profile}/despesas?periodo=2024"),
    ] {
        let html = app.get(path).await.assert_ok().text();
        let (_, page) = html.split_once(r#"type="application/json">"#).unwrap();
        let page: Value = serde_json::from_str(page.split_once("</script>").unwrap().0)?;
        links(&page["props"], &mut found);
    }

    assert!(found.len() > 100, "{found:?}");
    for path in &found {
        app.get(path).await.assert_ok().assert_inertia().url(path);
    }

    Ok(())
}

/// Everything the browser gets from the home page, as one text.
async fn home(app: &Application, query: &str) -> String {
    let page = app.get(format!("/{query}")).await;
    page.assert_ok();

    page.text().to_owned()
}

#[laravel::test]
async fn the_home_page_has_totals_and_no_names_before_a_search(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let left = [(FEBRUARY, "Exercício", "BBB"), ("2023-02-20T12:00", "Licença", "BBB")];
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (BRUNO, deputy(BRUNO, "Bruno Quimera", "AC", &left)),
    ]);
    let expenses = [
        expense(ANA, "2023-05", "600.00", &[]),
        expense(ANA, "2024-05", "300.00", &[("numSubCota", "999")]),
        expense(ANA, "2024-05", "100.00", &[("numSubCota", "996")]),
        expense(ANA, "2023-05", "-1.00", &[("numSubCota", "5")]),
        // November isn't settled, and a leader is nobody's expense.
        expense(ANA, "2024-11", "7000.00", &[]),
        expense(ANA, "2023-05", "5000.00", &[("ideCadastro", "")]),
    ];
    publish(&app, &registry, &expenses).await;

    app.get("/")
        .await
        .assert_inertia()
        .url("/")
        .equals("results", json!(null))
        .equals(
            "overview",
            json!({ "first": [2023, 2], "last": [2024, 8], "deputies": 513, "usedCents": 99_900 }),
        )
        .satisfies("categories", |categories: Vec<Value>| {
            let rows: Vec<_> = categories
                .iter()
                .map(|row| (row["label"].as_str().unwrap(), row["usedCents"].as_i64().unwrap()))
                .collect();

            rows[..2] == [("Combustíveis", 60_000), ("Passagens aéreas", 40_000)]
                && rows[5] == ("Divulgação do mandato", -100)
        })
        .equals("categories.0.share", 601)
        .equals("quota.lowestIn", "no Distrito Federal")
        .equals("quota.lowestCents", 3_658_246)
        .equals("quota.highestIn", "em Roraima");
    for query in ["", "?busca=q", "?busca=%21%21", "?a=quimera"] {
        let text = home(&app, query).await;
        assert!(!text.contains("Quimera") && !text.contains("Inventad"), "{query}");
    }

    Ok(())
}

#[laravel::test]
async fn the_home_page_finds_deputies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let changed = [(FEBRUARY, "Exercício", "AAA"), ("2024-10-01T12:00", "Exercício", "PEX")];
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &changed)),
        // Only in office in days that aren't settled, so never in a ranking...
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Quimera",
                "AC",
                &[("2024-12-01T12:00", "Exercício", "BBB")],
            ),
        ),
    ]);
    publish(&app, &registry, &[]).await;
    let found = |name, party, state, url| json!({ "name": name, "party": party, "state": state, "url": url });

    app.get("/?busca=quimera&a=b")
        .await
        .assert_inertia()
        .url("/?busca=quimera")
        .equals("search", "quimera")
        .equals("results.count", 2)
        .equals(
            "results.deputies",
            json!([
                found("Ana Quimera", "PEX", "São Paulo", "/deputados/900001-ana-quimera"),
                found("Bruno Quimera", "BBB", "Acre", "/deputados/900002-bruno-quimera"),
            ]),
        );
    for (text, count) in [("pex", 1), ("ac", 1), ("acre%20quim", 1), ("aaa", 0), ("ninguem", 0)] {
        app.get(format!("/?busca={text}"))
            .await
            .assert_inertia()
            .equals("results.count", count);
    }
    // The rest of the registry is from São Paulo, and only some are shown.
    app.get("/?busca=SP")
        .await
        .assert_inertia()
        .equals("results.count", 512)
        .has_count("results.deputies", 8);
    for path in ["/deputados/900001-ana-quimera", "/deputados/900002-bruno-quimera"] {
        app.get(path).await.assert_ok();
    }

    Ok(())
}
