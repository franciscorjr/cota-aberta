#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use chamber::{Row, SUPPLIER_CPF};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, FEBRUARY, deputy, expense, publish, registry};

const PAGE: &str = "/deputados/900001-ana-inventada/despesas";
const PROFILE: &str = "/deputados/900001-ana-inventada";
const INVOICE: &str = "https://www.camara.leg.br/cota-parlamentar/documentos/publ/1.pdf";

async fn publish_ana(app: &Application, expenses: &[Row]) {
    let registry = registry(&[(
        ANA,
        deputy(ANA, "Ana Inventada", "SP", &[(FEBRUARY, "Exercício", "AAA")]),
    )]);

    publish(app, &registry, expenses).await;
}

fn some() -> Vec<Row> {
    vec![
        expense(ANA, "2023-05", "100.00", &[("urlDocumento", INVOICE)]),
        expense(ANA, "2023-05", "20.00", &[("datEmissao", "2023-05-20T00:00:00")]),
        expense(ANA, "2023-05", "30.00", &[("datEmissao", "")]),
        expense(
            ANA,
            "2023-06",
            "-5.00",
            &[("numSubCota", "999"), ("indTipoDocumento", "3")],
        ),
        expense(
            ANA,
            "2023-06",
            "8.00",
            &[("numSubCota", "996"), ("txtCNPJCPF", SUPPLIER_CPF)],
        ),
        expense(ANA, "2024-05", "10.00", &[]),
        expense(ANA, "2024-11", "7.00", &[("urlDocumento", "https://example.com/1.pdf")]),
    ]
}

#[laravel::test]
async fn expenses_come_from_the_newest_month(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_ana(&app, &some()).await;

    app.get(PAGE)
        .await
        .assert_ok()
        .assert_inertia()
        .component("DeputyExpenses")
        .url(PAGE)
        .equals("profileUrl", PROFILE)
        .equals("count", 5)
        .satisfies("expenses", |expenses: Vec<Value>| {
            let amounts: Vec<_> = expenses
                .iter()
                .map(|expense| expense["usedCents"].as_i64().unwrap())
                .collect();

            // In a month, by the date of the invoice, and the ones without it at the end.
            amounts[2..] == [2000, 10_000, 3000] && amounts[..2].iter().sum::<i64>() == 300
        })
        .equals("expenses.3.invoiceUrl", INVOICE)
        .equals("expenses.3.issuedOn", "2023-05-10")
        .equals("expenses.4.issuedOn", json!(null))
        .equals("expenses.4.invoiceUrl", json!(null));

    // Only the Chamber's site is linked to.
    app.get(format!("{PAGE}?periodo=2024"))
        .await
        .assert_inertia()
        .equals("expenses.0.isPartial", true)
        .equals("expenses.0.invoiceUrl", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_total_is_the_one_of_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_ana(&app, &some()).await;

    for (query, settled, partial) in [
        ("", 15_300, 0),
        ("?periodo=2024", 1000, 700),
        ("?periodo=57", 16_300, 700),
    ] {
        app.get(format!("{PAGE}{query}"))
            .await
            .assert_inertia()
            .equals("settledCents", settled)
            .equals("partialCents", partial)
            .equals("hasPartial", partial > 0);
        app.get(format!("{PROFILE}{query}"))
            .await
            .assert_inertia()
            .equals("usage.usedCents", settled)
            .equals("expensesUrl", format!("{PAGE}{query}"));
    }

    Ok(())
}

#[laravel::test]
async fn filters_change_the_total(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_ana(&app, &some()).await;

    for (query, count, settled) in [
        ("?mes=2023-05", 3, 15_000),
        ("?mes=2023-05&despesa=veiculos", 0, 0),
        ("?despesa=passagens", 1, -500),
        ("?despesa=missao-oficial", 1, 800),
        ("?mes=2023-06&despesa=missao-oficial", 1, 800),
    ] {
        app.get(format!("{PAGE}{query}"))
            .await
            .assert_ok()
            .assert_inertia()
            .url(&format!("{PAGE}{query}"))
            .equals("count", count)
            .equals("settledCents", settled)
            .equals("clearUrl", PAGE);
    }
    // The kinds of expense add up to the whole.
    let mut total = 0;
    for kind in [
        "passagens",
        "missao-oficial",
        "divulgacao",
        "escritorio",
        "veiculos",
        "combustiveis",
        "outras",
    ] {
        app.get(format!("{PAGE}?periodo=57&despesa={kind}"))
            .await
            .assert_inertia()
            .satisfies("settledCents", |cents: i64| {
                total += cents;
                true
            });
    }
    assert_eq!(total, 16_300);

    Ok(())
}

#[laravel::test]
async fn invalid_filters_are_dropped(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_ana(&app, &some()).await;

    for query in [
        "?mes=2024-05",
        "?mes=2023-01",
        "?mes=2023-13",
        "?mes=2023-5",
        "?mes=2023-+5",
        "?despesa=fuel",
        "?pagina=2",
        "?pagina=0",
        "?periodo=2023",
        "?a=b",
    ] {
        app.get(format!("{PAGE}{query}"))
            .await
            .assert_ok()
            .assert_inertia()
            .url(PAGE)
            .equals("count", 5);
    }
    app.get("/deputados/900001-x/despesas?mes=2023-05&a=b")
        .await
        .assert_status(301)
        .assert_redirect_to(format!("{PAGE}?mes=2023-05"));
    app.get("/deputados/1-ninguem/despesas").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn each_page_has_fifty_expenses(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // Identical rows are different expenses.
    let expenses: Vec<_> = (0..101).map(|_| expense(ANA, "2023-05", "1.00", &[])).collect();
    publish_ana(&app, &expenses).await;

    app.get(PAGE)
        .await
        .assert_inertia()
        .has_count("expenses", 50)
        .equals("count", 101)
        .equals("settledCents", 10_100)
        .equals("pages", 3)
        .equals("nextUrl", format!("{PAGE}?pagina=2"));
    app.get(format!("{PAGE}?pagina=3"))
        .await
        .assert_inertia()
        .has_count("expenses", 1)
        .equals("nextUrl", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_range_shows_the_number_of_the_ranking(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_ana(&app, &some()).await;
    let range = format!("{PAGE}?de=2023-05&ate=2023-06");

    app.get(format!("{range}&periodo=2024&mes=2023-05"))
        .await
        .assert_ok()
        .assert_inertia()
        .url(&range)
        .equals("period.label", "maio a junho de 2023")
        .equals("settledCents", 15_300)
        .equals("count", 5)
        .equals("profileUrl", PROFILE)
        // Only the option of every month.
        .has_count("months", 1);
    app.get(format!("{range}&despesa=passagens-e-missao"))
        .await
        .assert_inertia()
        .equals("settledCents", 300)
        .equals("count", 2);
    // The months that aren't settled stay out, as in the ranking.
    app.get(format!("{PAGE}?de=2024-05&ate=2024-11"))
        .await
        .assert_inertia()
        .equals("settledCents", 1000)
        .equals("count", 1)
        .equals("hasPartial", false);
    app.get(format!("{PAGE}?de=2024-10&ate=2024-11"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("count", 0)
        .equals("hasSettled", false);
    app.get(format!("{PAGE}?de=2023-06&ate=2023-05"))
        .await
        .assert_inertia()
        .url(PAGE);

    Ok(())
}

#[laravel::test]
async fn both_kinds_of_flight_can_be_added_up_in_a_period(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let flights = [("998", "3.00"), ("999", "4.00"), ("996", "5.00"), ("3", "6.00")]
        .map(|(code, amount)| expense(ANA, "2023-05", amount, &[("numSubCota", code)]));
    publish_ana(&app, &flights).await;

    for (expense, cents) in [
        ("passagens-e-missao", 1200),
        ("passagens", 700),
        ("missao-oficial", 500),
    ] {
        app.get(format!("{PAGE}?despesa={expense}"))
            .await
            .assert_inertia()
            .url(&format!("{PAGE}?despesa={expense}"))
            .equals("settledCents", cents);
    }

    Ok(())
}

/// Ana left in March of 2023, and April had a late adjustment.
#[laravel::test]
async fn the_months_out_of_office_are_known(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let registry = registry(&[(
        ANA,
        deputy(
            ANA,
            "Ana Inventada",
            "SP",
            &[(FEBRUARY, "Exercício", "AAA"), ("2023-03-10T10:00", "Licença", "AAA")],
        ),
    )]);
    let expenses = [
        expense(ANA, "2023-02", "10.00", &[]),
        expense(ANA, "2023-04", "-5.00", &[]),
    ];
    publish(&app, &registry, &expenses).await;

    for (query, was_in_office, count) in [
        ("?periodo=2023", true, 2),
        ("?periodo=57", true, 2),
        ("?periodo=2024", false, 0),
        ("?periodo=2023&mes=2023-03", true, 0),
        ("?periodo=2023&mes=2023-04", false, 1),
        ("?periodo=2023&mes=2023-05", false, 0),
        ("?de=2023-04&ate=2023-05", false, 1),
    ] {
        app.get(format!("{PAGE}{query}"))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("wasInOffice", was_in_office)
            .equals("count", count);
    }

    Ok(())
}

#[laravel::test]
async fn a_missing_invoice_says_if_it_is_the_rule_of_its_kind(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let expenses = ["3", "9", "10", "40", "996", "998", "999"].map(|code| {
        expense(
            ANA,
            "2023-05",
            "1.00",
            &[("numSubCota", code), ("txtDescricao", code), ("urlDocumento", "")],
        )
    });
    let published = expense(
        ANA,
        "2023-05",
        "2.00",
        &[("numSubCota", "9"), ("urlDocumento", INVOICE)],
    );
    publish_ana(&app, &[&expenses[..], &[published]].concat()).await;

    app.get(PAGE)
        .await
        .assert_inertia()
        .satisfies("expenses", |expenses: Vec<Value>| {
            expenses.len() == 8
                && expenses.iter().all(|expense| {
                    let is_withheld = expense["kind"] != "3" && expense["invoiceUrl"].is_null();

                    expense["isWithheld"] == is_withheld
                })
        });

    Ok(())
}
