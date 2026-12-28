#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/scripts.rs"]
mod scripts;
#[path = "support/site.rs"]
mod site;

use std::collections::BTreeSet;

use chamber::{BIRTH, CARD, DEPUTY_CPF, EMAIL, PASSENGER, SUPPLIER_CPF};
use laravel::storage;
use laravel::testing::prelude::*;
use scripts::EXTERNAL_PROPERTIES;
use serde_json::Value;
use site::{ANA, BRUNO, FEBRUARY, deputy, expense, publish, registry};

/// The links the pages have on their own. The other ones come from the server.
const FIXED: [&str; 9] = [
    "/",
    "/ranking",
    "/ranking?sentido=menor",
    "/comparar",
    "/perguntar",
    "/metodologia",
    "/conectar-ia",
    "/?busca=quimera",
    "/comparar?busca=quimera",
];

/// Every address inside of a page's data.
fn addresses(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if text.starts_with('/') => {
            found.insert(text.clone());
        }
        Value::Array(values) => values.iter().for_each(|value| addresses(value, found)),
        Value::Object(fields) => fields.values().for_each(|value| addresses(value, found)),
        _ => {}
    }
}

/// The properties with addresses of other sites. The photo is an image, and never a link.
fn external(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Array(values) => values.iter().for_each(|value| external(value, found)),
        Value::Object(fields) => {
            for (name, value) in fields {
                match value {
                    Value::String(text) if text.starts_with("http") && !text.starts_with("http://localhost") => {
                        found.insert(name.clone());
                    }
                    _ => external(value, found),
                }
            }
        }
        _ => {}
    }
}

/// Only the invented deputies of the test, because the other ones have the same pages.
fn is_worth_visiting(address: &str) -> bool {
    !address.starts_with("/deputados/") || address.contains("quimera")
}

fn asking() -> Application {
    app::testing::configure().with_env("ASK_MODE", "on").create()
}

#[laravel::test(app = asking)]
async fn every_link_opens_a_page_without_personal_data(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let left = [(FEBRUARY, "Exercício", "BBB"), ("2023-07-01T12:00", "Licença", "BBB")];
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (BRUNO, deputy(BRUNO, "Bruno Quimera", "AC", &left)),
    ]);
    let name = format!("FULANA INVENTADA {SUPPLIER_CPF}");
    let company = [("txtCNPJCPF", "11222333000181"), ("txtFornecedor", name.as_str())];
    let expenses = [
        expense(ANA, "2023-05", "300.00", &company),
        expense(BRUNO, "2023-06", "20.00", &company),
        expense(ANA, "2024-11", "7.00", &company),
        expense(
            ANA,
            "2023-05",
            "10.00",
            &[("txtCNPJCPF", SUPPLIER_CPF), ("txtFornecedor", &name)],
        ),
    ];
    publish(&app, &registry, &expenses).await;

    // From the closest pages to the farthest. The filters combine in thousands of ways...
    let mut found: Vec<String> = FIXED.map(Into::into).into();
    let mut index = 0;
    let mut others = BTreeSet::new();
    while index < found.len().min(500) {
        let address = found[index].clone();
        let page = app.get(&address).await;
        assert_eq!(page.status(), 200, "{address}");
        let text = page.text();
        for secret in [SUPPLIER_CPF, "123.456.789", DEPUTY_CPF, PASSENGER, CARD, EMAIL, BIRTH] {
            assert!(!text.contains(secret), "{address} contains {secret}");
        }

        let (_, data) = text.split_once(r#"type="application/json">"#).unwrap();
        let (data, _) = data.split_once("</script>").unwrap();
        let mut links = BTreeSet::new();
        let data = serde_json::from_str(data)?;
        addresses(&data, &mut links);
        external(&data, &mut others);
        for link in links {
            if is_worth_visiting(&link) && !found.contains(&link) {
                found.push(link);
            }
        }
        index += 1;
    }

    // A new one must be in the list, which another test uses to find links without the component.
    assert!(
        others
            .iter()
            .all(|name| name == "photoUrl" || EXTERNAL_PROPERTIES.contains(&name.as_str())),
        "{others:?}"
    );
    assert!(others.contains("chamberUrl") && others.contains("whatsappUrl"));

    for start in [
        "/fornecedores/11222333000181",
        "/deputados/900002-bruno-quimera/despesas",
        "/comparar?ids=",
    ] {
        assert!(
            found[..index].iter().any(|address| address.starts_with(start)),
            "{start}"
        );
    }

    Ok(())
}
