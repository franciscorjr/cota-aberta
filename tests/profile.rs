#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use chamber::{BIRTH, CARD, COMMITTEE, DEPUTY_CPF, EMAIL, PASSENGER, Registry, SUPPLIER_CPF, leader, member};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

const DIOGO: i32 = CARLA + 1;
const NEVER: i32 = CARLA + 2;
/// Someone of the default registry, in office since the first day.
const ANYONE: i32 = CARLA + 3;

const ANA_PAGE: &str = "/deputados/900001-ana-inventada";

/// Ana was always in office. Bruno was for 38 days in 2023. Carla only is since October 2024, whose
/// month isn't settled. Diogo entered in 2024, and `NEVER` was never in office.
fn people() -> Registry {
    let mut registry = registry(&[
        (
            ANA,
            deputy(
                ANA,
                "Ana Inventada",
                "SP",
                &[(FEBRUARY, "Exercício", "AAA"), ("2024-03-10T10:00", "Exercício", "BBB")],
            ),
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
            deputy(
                DIOGO,
                "Diogo Inventado",
                "AC",
                &[("2024-02-01T10:00", "Exercício", "AAA")],
            ),
        ),
        (
            NEVER,
            deputy(NEVER, "Nunca Inventada", "AC", &[(FEBRUARY, "SUPLENCIA", "AAA")]),
        ),
    ]);
    registry.1.leaders.extend([
        (
            57,
            leader(
                ANA,
                "Vice-Líder",
                ("Partido Político", "AAA"),
                ("2023-03-01", Some("2023-05-31")),
            ),
        ),
        (
            57,
            leader(ANA, "Líder", ("Minoria no CN", "Minoria no CN"), ("2024-02-01", None)),
        ),
    ]);
    registry.1.members.push((
        57,
        member(ANA, "Presidente", COMMITTEE, ("2023-03-15", Some("2024-03-14"))),
    ));

    registry
}

fn expenses() -> Vec<chamber::Row> {
    let supplier = |name: &'static str, document: &'static str| [("txtFornecedor", name), ("txtCNPJCPF", document)];

    vec![
        expense(ANA, "2023-05", "100.00", &supplier("LOJA ANTIGA", "11222333000181")),
        expense(ANA, "2023-06", "300.00", &supplier("LOJA NOVA", "11222333000181")),
        // Two companies with the same made-up document, and two people with the same mask.
        expense(ANA, "2023-07", "250.00", &supplier("ESTRANGEIRA A", "00000000000006")),
        expense(ANA, "2023-07", "200.00", &supplier("ESTRANGEIRA B", "00000000000006")),
        expense(ANA, "2023-08", "150.00", &supplier("PESSOA A", SUPPLIER_CPF)),
        expense(ANA, "2023-08", "140.00", &supplier("PESSOA B", SUPPLIER_CPF)),
        expense(
            ANA,
            "2023-08",
            "-30.00",
            &[("numSubCota", "999"), ("indTipoDocumento", "3")],
        ),
        expense(ANA, "2024-05", "10.00", &[]),
        expense(ANA, "2024-11", "7.00", &[]),
        expense(CARLA, "2023-04", "5.00", &[]),
        expense(CARLA, "2024-10", "3.00", &[]),
    ]
}

async fn publish_people(app: &Application) {
    publish(app, &people(), &expenses()).await;
}

#[laravel::test]
async fn a_whole_year_has_every_measure(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get(ANA_PAGE)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile")
        .url(ANA_PAGE)
        .equals("name", "Ana Inventada")
        .equals("party", "AAA")
        .equals("state", "São Paulo")
        .equals("ofState", "de São Paulo")
        .equals("initials", "AI")
        .equals("terms", json!([{ "firstDay": "2023-02-01", "lastDay": null }]))
        .equals("period.label", "2023")
        .equals("status", "settled")
        .equals("usage.usedCents", 111_000)
        .equals("usage.baseQuotaCents", 47_121_063)
        .equals("usage.share", 2)
        .equals("usage.averageCents", 10_091)
        .equals("usage.position", 1)
        .equals("usage.compared", 509)
        .equals("rankingUrl", "/ranking")
        .has_count("bars", 11)
        .equals("bars.3.settledCents", 10_000)
        .equals("bars.3.wasInOffice", true)
        // The roles of the year, from the newest to the oldest.
        .equals("roles.0.name", "Presidente: Comissão Inventada")
        .equals("roles.1.name", "Vice-líder do partido: AAA")
        .has_count("roles", 2)
        .has_count("expenses", 4)
        .equals("expenses.0.usedCents", 15_000)
        .equals("parties.0.name", "BBB")
        .equals("parties.1.name", "AAA")
        .equals("chamberUrl", format!("https://www.camara.leg.br/deputados/{ANA}"));

    Ok(())
}

#[laravel::test]
async fn suppliers_with_different_names_are_never_mixed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get(ANA_PAGE).await.assert_inertia().equals(
        "suppliers",
        json!([
            { "name": "LOJA NOVA", "url": "/fornecedores/11222333000181?periodo=2023", "document": "11.222.333/0001-81", "usedCents": 40_000 },
            { "name": "ESTRANGEIRA A", "url": null, "document": null, "usedCents": 25_000 },
            { "name": "ESTRANGEIRA B", "url": null, "document": null, "usedCents": 20_000 },
            { "name": "PESSOA A", "url": null, "document": "***.456.789-**", "usedCents": 15_000 },
            { "name": "PESSOA B", "url": null, "document": "***.456.789-**", "usedCents": 14_000 },
        ]),
    );

    Ok(())
}

#[laravel::test]
async fn a_negative_category_keeps_its_sign(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get(ANA_PAGE)
        .await
        .assert_inertia()
        .satisfies("categories", |categories: Vec<Value>| {
            let total: i64 = categories
                .iter()
                .filter_map(|category| category["usedCents"].as_i64())
                .sum();
            let last = categories.last().unwrap();

            total == 111_000
                && last["label"] == "Passagens aéreas"
                && last["usedCents"] == -3000
                && last["share"] == -27
        });

    Ok(())
}

#[laravel::test]
async fn each_category_leads_to_the_expenses_that_add_up_to_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut expenses = expenses();
    expenses.push(expense(ANA, "2023-09", "80.00", &[("numSubCota", "996")]));
    publish(&app, &people(), &expenses).await;

    for (query, count) in [("?periodo=2023", 3), ("?periodo=2024", 1), ("?periodo=57", 3)] {
        let mut categories: Vec<Value> = Vec::new();
        app.get(format!("{ANA_PAGE}{query}"))
            .await
            .assert_inertia()
            .satisfies("categories", |found: Vec<Value>| {
                categories = found;
                true
            });

        assert_eq!(categories.len(), count, "{query}");
        for category in categories {
            // The months that aren't settled are apart in both pages.
            app.get(category["url"].as_str().unwrap())
                .await
                .assert_ok()
                .assert_inertia()
                .equals("settledCents", category["usedCents"].clone())
                .satisfies("categories", |choices: Vec<Value>| {
                    choices
                        .iter()
                        .any(|choice| choice["selected"] == true && choice["label"] == category["label"])
                });
        }
    }

    Ok(())
}

#[laravel::test]
async fn partial_months_are_only_in_the_chart_and_the_expenses(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get(format!("{ANA_PAGE}?periodo=2024"))
        .await
        .assert_inertia()
        .equals("party", "BBB")
        .equals("usage.usedCents", 1000)
        .equals("period.settledUntil", json!([2024, 8]))
        .has_count("bars", 12)
        .equals("bars.10.partialCents", 700)
        .equals("bars.10.hasPartial", true)
        .equals("expenses.0.isPartial", true)
        .equals("roles.0.name", "Líder: Minoria no Congresso");
    // In the legislature, the bar of a year has a part of each.
    app.get(format!("{ANA_PAGE}?periodo=57"))
        .await
        .assert_inertia()
        .equals("period.label", "2023 a 2024")
        .equals("usage.usedCents", 112_000)
        .has_count("bars", 2)
        .equals("bars.1.month", json!(null))
        .equals("bars.1.settledCents", 1000)
        .equals("bars.1.partialCents", 700)
        .equals("bars.1.hasPartial", true)
        .equals("bars.0.hasPartial", false)
        .has_count("roles", 3);

    Ok(())
}

#[laravel::test]
async fn few_days_in_office_have_measures_but_no_position(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get("/deputados/900002-bruno-inventado")
        .await
        .assert_inertia()
        .equals("period.label", "2023")
        .equals("ofState", "da Bahia")
        .equals("usage.position", json!(null))
        .equals("usage.share", 0)
        .satisfies("usage.exerciseDays", |days: i64| (1..90).contains(&days))
        .equals("usage.minExerciseDays", 90)
        .has_count("categories", 0);

    Ok(())
}

#[laravel::test]
async fn a_period_out_of_office_is_explained(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    // Without expenses, there are links to where the deputy was in office.
    app.get("/deputados/900002-bruno-inventado?periodo=2024")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status", "absent")
        .equals("usage", json!(null))
        .equals("usedCents", json!(null))
        .has_count("bars", 0)
        .has_count("periodsInOffice", 1)
        .equals("periodsInOffice.0.label", "2023")
        .equals("periodsInOffice.0.url", "/deputados/900002-bruno-inventado");
    // With them, they are adjustments of older periods.
    app.get("/deputados/900003-carla-inventada?periodo=2023")
        .await
        .assert_inertia()
        .equals("status", "adjustments")
        .equals("usage", json!(null))
        .equals("usedCents", 500)
        .equals("bars.2.wasInOffice", false)
        .equals("bars.2.settledCents", 500);

    Ok(())
}

#[laravel::test]
async fn months_that_are_not_settled_have_no_share(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get("/deputados/900003-carla-inventada")
        .await
        .assert_inertia()
        .equals("period.label", "2024")
        .equals("status", "unsettled")
        .equals("usage", json!(null))
        .equals("usedCents", json!(null))
        .has_count("suppliers", 0)
        .equals("bars.9.partialCents", 300)
        .has_count("expenses", 1);

    Ok(())
}

#[laravel::test]
async fn each_deputy_opens_in_their_own_period(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    for (path, period) in [
        (ANA_PAGE, "2023"),
        ("/deputados/900002-bruno-inventado", "2023"),
        ("/deputados/900003-carla-inventada", "2024"),
        ("/deputados/900004-diogo-inventado", "2024"),
    ] {
        app.get(path)
            .await
            .assert_ok()
            .assert_inertia()
            .url(path)
            .equals("period.label", period);
    }

    Ok(())
}

#[laravel::test]
async fn someone_who_used_nothing_has_zero(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    app.get(format!("/deputados/{ANYONE}-deputada-inventada"))
        .await
        .assert_inertia()
        .equals("status", "settled")
        .equals("usage.share", 0)
        .equals("usage.usedCents", 0)
        .has_count("expenses", 0);

    Ok(())
}

#[laravel::test]
async fn each_deputy_has_a_single_address(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    for (path, address) in [
        ("/deputados/900001", ANA_PAGE.to_owned()),
        ("/deputados/900001-outro-nome", ANA_PAGE.to_owned()),
        ("/deputados/900001-ANA-INVENTADA?periodo=2023", ANA_PAGE.to_owned()),
        ("/deputados/900001-x?periodo=57", format!("{ANA_PAGE}?periodo=57")),
        ("/deputados/900001-x?periodo=1999&a=b", ANA_PAGE.to_owned()),
    ] {
        app.get(path)
            .await
            .assert_status(301)
            .assert_header("Location", &address);
    }
    for path in [
        "/deputados/1-ninguem".to_owned(),
        "/deputados/abc".to_owned(),
        "/deputados/-1".to_owned(),
        "/deputados/99999999999999999999-ana".to_owned(),
        // Listed by the Chamber, but never in office.
        format!("/deputados/{NEVER}-nunca-inventada"),
    ] {
        app.get(&path).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn no_page_has_personal_data(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let name = format!("FULANA INVENTADA {SUPPLIER_CPF}");
    let personal = [("txtFornecedor", name.as_str()), ("txtCNPJCPF", SUPPLIER_CPF)];
    publish(&app, &people(), &[expense(ANA, "2023-05", "100.00", &personal)]).await;

    for path in [
        "/ranking".to_owned(),
        ANA_PAGE.to_owned(),
        format!("{ANA_PAGE}/despesas"),
    ] {
        let page = app.get(&path).await.assert_ok().text();
        assert_eq!(page.contains("FULANA INVENTADA ***.456.789-**"), path != "/ranking");
        for secret in [SUPPLIER_CPF, "123.456.789", DEPUTY_CPF, PASSENGER, CARD, EMAIL, BIRTH] {
            assert!(!page.contains(secret), "{path} contains {secret}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn without_a_version_there_are_no_profiles(app: Application) {
    app.get(ANA_PAGE).await.assert_status(503);
}
