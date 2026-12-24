#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use chamber::Row;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

const COMPANY: &str = "11222333000181";
const PAGE: &str = "/fornecedores/11222333000181";

/// An expense paid to this supplier.
fn paid(deputy_id: i32, month: &str, amount: &str, document: &str, changes: &[(&'static str, &str)]) -> Row {
    let mut values = vec![("txtCNPJCPF", document), ("txtFornecedor", "GRÁFICA QUIMERA")];
    values.extend(changes);

    expense(deputy_id, month, amount, &values)
}

/// Ana was in the same party until the end, Bruno left in 2023 and Carla changed hers in 2024.
async fn publish_three(app: &Application, expenses: &[Row]) {
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Quimera",
                "AC",
                &[(FEBRUARY, "Exercício", "BBB"), ("2023-07-01T12:00", "Licença", "BBB")],
            ),
        ),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Quimera",
                "RJ",
                &[(FEBRUARY, "Exercício", "AAA"), ("2024-03-01T12:00", "Exercício", "CCC")],
            ),
        ),
    ]);
    publish(app, &registry, expenses).await;
}

#[laravel::test]
async fn a_supplier_has_what_each_deputy_paid(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let invoice = "https://www.camara.leg.br/cota-parlamentar/documentos/1.pdf";
    let expenses = [
        paid(
            ANA,
            "2023-05",
            "300.00",
            COMPANY,
            &[("txtFornecedor", "Grafica Antiga")],
        ),
        paid(CARLA, "2023-05", "100.00", COMPANY, &[]),
        paid(BRUNO, "2024-02", "50.00", COMPANY, &[]),
        paid(ANA, "2024-05", "350.00", COMPANY, &[("urlDocumento", invoice)]),
        // November isn't settled, and a leader is nobody's expense.
        paid(ANA, "2024-11", "7000.00", COMPANY, &[("numSubCota", "5")]),
        paid(ANA, "2024-12", "9000.00", COMPANY, &[("ideCadastro", "")]),
    ];
    publish_three(&app, &expenses).await;

    app.get(PAGE)
        .await
        .assert_ok()
        .assert_header("X-Robots-Tag", "noindex")
        .assert_header_missing("X-Page-Cache")
        .assert_inertia()
        .component("Supplier")
        .url(PAGE)
        .equals("name", "GRÁFICA QUIMERA")
        .equals("cnpj", "11.222.333/0001-81")
        .equals("otherNames", json!(["Grafica Antiga"]))
        .equals("otherNameCount", 1)
        .equals(
            "received",
            json!({ "usedCents": 80_000, "deputies": 3, "onlyCategory": "Combustíveis" }),
        )
        .equals(
            "payers",
            json!([
                { "name": "Ana Quimera", "url": "/deputados/900001-ana-quimera?periodo=57",
                  "expensesUrl": "/deputados/900001-ana-quimera/despesas?periodo=57&fornecedor=11222333000181",
                  "party": "AAA",
                  "state": "São Paulo", "usedCents": 65_000, "share": 813 },
                { "name": "Carla Quimera", "url": "/deputados/900003-carla-quimera?periodo=57",
                  "expensesUrl": "/deputados/900003-carla-quimera/despesas?periodo=57&fornecedor=11222333000181",
                  "party": "CCC",
                  "state": "Rio de Janeiro", "usedCents": 10_000, "share": 125 },
                { "name": "Bruno Quimera", "url": "/deputados/900002-bruno-quimera?periodo=57",
                  "expensesUrl": "/deputados/900002-bruno-quimera/despesas?periodo=57&fornecedor=11222333000181",
                  "party": "BBB",
                  "state": "Acre", "usedCents": 5_000, "share": 63 },
            ]),
        )
        .equals(
            "years",
            json!([
                { "year": 2023, "firstMonth": 2, "lastMonth": 12, "usedCents": 40_000, "bar": 1000, "isChosen": true },
                { "year": 2024, "firstMonth": 1, "lastMonth": 8, "usedCents": 40_000, "bar": 1000, "isChosen": true },
            ]),
        )
        .has_count("payments", 5)
        .equals("payments.0.usedCents", 700_000)
        .equals("payments.0.isPartial", true)
        .equals("payments.0.kind", "Categoria inventada")
        .equals("payments.1.invoiceUrl", invoice)
        .equals("payments.1.isPartial", false)
        .equals("periodsReceived", json!([]));
    // The parties are the ones at the end of the period, and the last known one of who was out.
    app.get(format!("{PAGE}?periodo=2023"))
        .await
        .assert_inertia()
        .equals("payers.1.party", "AAA")
        .equals("years.0.isChosen", true)
        .equals("years.1.isChosen", false);
    app.get(format!("{PAGE}?periodo=2024"))
        .await
        .assert_inertia()
        .equals("received.usedCents", 40_000)
        .equals("payers.1.name", "Bruno Quimera")
        .equals("payers.1.party", "BBB")
        .satisfies("payers", |payers: Vec<Value>| payers.len() == 2);
    for path in [
        "/deputados/900002-bruno-quimera?periodo=57",
        "/deputados/900002-bruno-quimera?periodo=2024",
    ] {
        app.get(path).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn only_companies_that_deputies_paid_have_a_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let expenses = [
        paid(ANA, "2023-05", "300.00", COMPANY, &[]),
        paid(ANA, "2023-05", "10.00", "12.abc.345/01DE-35", &[]),
        paid(
            ANA,
            "2023-05",
            "10.00",
            "123.456.789-09",
            &[("txtFornecedor", "PESSOA INVENTADA")],
        ),
        paid(ANA, "2023-05", "10.00", "00000000000006", &[]),
        paid(ANA, "2023-05", "10.00", "55666777000181", &[("ideCadastro", "")]),
    ];
    publish_three(&app, &expenses).await;

    app.get("/fornecedores/12ABC34501DE35").await.assert_ok();
    for (address, url) in [
        ("11.222.333%2F0001-81", PAGE),
        ("11.222.333/0001-81", PAGE),
        (
            "11222333/0001-81?periodo=2023&a=b",
            "/fornecedores/11222333000181?periodo=2023",
        ),
        ("12abc34501de35", "/fornecedores/12ABC34501DE35"),
        ("12.abc.345/01de-35", "/fornecedores/12ABC34501DE35"),
    ] {
        app.get(format!("/fornecedores/{address}"))
            .await
            .assert_status(301)
            .assert_redirect_to(url);
    }
    for address in [
        "123.456.789-09",
        "12345678909",
        "***.456.789-**",
        "00000000000006",
        "55666777000181",
        "99888777000181",
        "1122233300018",
        "112223330001811",
        "11222333/0001/81",
        "quimera",
        "%C3%A911222333000",
    ] {
        app.get(format!("/fornecedores/{address}")).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn a_period_without_a_total_is_explained(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (partial, credited, old) = ("12345678000195", "22333444000181", "33444555000181");
    let expenses = [
        paid(ANA, "2024-11", "10.00", partial, &[]),
        paid(ANA, "2023-05", "10.00", credited, &[]),
        paid(CARLA, "2023-05", "-30.00", credited, &[]),
        paid(ANA, "2023-05", "10.00", old, &[]),
    ];
    publish_three(&app, &expenses).await;

    app.get(format!("/fornecedores/{partial}"))
        .await
        .assert_inertia()
        .equals("received", json!(null))
        .equals("payers", json!([]))
        .has_count("payments", 1);
    app.get(format!("/fornecedores/{partial}?periodo=2023"))
        .await
        .assert_inertia()
        .has_count("payments", 0)
        .equals(
            "periodsReceived",
            json!([{ "label": "2024", "url": format!("/fornecedores/{partial}?periodo=2024"), "selected": false }]),
        );
    app.get(format!("/fornecedores/{credited}"))
        .await
        .assert_inertia()
        .equals("received.usedCents", -2_000)
        .equals("payers.0.share", json!(null))
        .equals("payers.1.usedCents", -3_000);
    app.get(format!("/fornecedores/{old}?periodo=2024"))
        .await
        .assert_inertia()
        .equals("received", json!(null))
        .equals("periodsReceived.0.label", "2023");

    Ok(())
}

#[laravel::test]
async fn the_deputies_are_split_in_pages(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let expenses: Vec<_> = (0..51)
        .map(|index| paid(ANA + index, "2023-05", &format!("{}.00", 100 + index), COMPANY, &[]))
        .collect();
    publish_three(&app, &expenses).await;

    app.get(PAGE)
        .await
        .assert_inertia()
        .has_count("payers", 50)
        .equals("payers.0.usedCents", 15_000)
        .equals("previousUrl", json!(null))
        .equals("nextUrl", format!("{PAGE}?pagina=2"));
    app.get(format!("{PAGE}?pagina=2"))
        .await
        .assert_inertia()
        .url(&format!("{PAGE}?pagina=2"))
        .has_count("payers", 1)
        .equals("payers.0.name", "Ana Quimera")
        .equals("previousUrl", PAGE);
    app.get(format!("{PAGE}?pagina=3"))
        .await
        .assert_inertia()
        .url(PAGE)
        .equals("page", 1);

    Ok(())
}

#[laravel::test]
async fn the_expenses_of_a_deputy_are_filtered_by_supplier(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let expenses = [
        paid(ANA, "2023-05", "300.00", COMPANY, &[]),
        paid(ANA, "2023-06", "-20.00", COMPANY, &[("numSubCota", "999")]),
        paid(ANA, "2024-05", "40.00", COMPANY, &[]),
        paid(ANA, "2024-11", "7.00", COMPANY, &[]),
        paid(ANA, "2023-05", "11.00", "22333444000181", &[]),
        paid(ANA, "2023-05", "12.00", "123.456.789-09", &[]),
        paid(ANA, "2023-05", "13.00", "00000000000006", &[]),
        paid(BRUNO, "2023-05", "14.00", COMPANY, &[]),
    ];
    publish_three(&app, &expenses).await;
    let address = "/deputados/900001-ana-quimera/despesas";

    // The same amount as in the supplier's page.
    for period in ["57", "2023", "2024"] {
        let supplier = app.get(format!("{PAGE}?periodo={period}")).await;
        supplier.assert_inertia().satisfies("payers.0", |payer: Value| {
            assert_eq!(payer["name"], "Ana Quimera");
            assert_eq!(
                payer["expensesUrl"],
                format!("{address}?periodo={period}&fornecedor={COMPANY}")
            );
            true
        });
        let page = app
            .get(format!("{address}?periodo={period}&fornecedor={COMPANY}"))
            .await;
        page.assert_inertia().satisfies("settledCents", |used_cents: i64| {
            supplier.assert_inertia().equals("payers.0.usedCents", used_cents);
            true
        });
    }
    app.get(format!(
        "{address}?fornecedor=11.222.333/0001-81&despesa=passagens&mes=2023-06&periodo=57"
    ))
    .await
    .assert_inertia()
    .url(&format!(
        "{address}?periodo=57&mes=2023-06&despesa=passagens&fornecedor={COMPANY}"
    ))
    .equals("count", 1)
    .equals("settledCents", -2_000)
    .equals("supplier.name", "GRÁFICA QUIMERA")
    .equals(
        "supplier.removeUrl",
        format!("{address}?periodo=57&mes=2023-06&despesa=passagens"),
    )
    .equals("clearUrl", format!("{address}?periodo=57"))
    .equals("expenses.0.supplierUrl", format!("{PAGE}?periodo=57"));
    // The period keeps the supplier, which may have received nothing in it.
    app.get(format!("{address}?periodo=2024&fornecedor=22333444000181"))
        .await
        .assert_inertia()
        .equals("count", 0)
        .equals("supplier.name", "GRÁFICA QUIMERA");
    for other in ["12345678909", "00000000000006", "99888777000181", "quimera", ""] {
        app.get(format!("{address}?periodo=57&fornecedor={other}"))
            .await
            .assert_inertia()
            .url(&format!("{address}?periodo=57"))
            .equals("supplier", json!(null))
            .equals("count", 7)
            .satisfies("expenses", |expenses: Vec<Value>| {
                let links = expenses.iter().filter(|expense| expense["supplierUrl"].is_string());

                links.count() == 5
            });
    }

    Ok(())
}
