#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/site.rs"]
mod site;

use chamber::{FIRST_DEPUTY, PASSENGER, SUPPLIER_CPF};
use laravel::storage;
use laravel::testing::prelude::*;
use mcp::{call, questions, request};
use serde_json::json;
use site::{ANA, BRUNO, FEBRUARY, deputy, expense, publish, registry};

const COMPANY: &str = "12345678000195";
const PERSON: &str = "FULANA INVENTADA";
const VISITOR: [u8; 4] = [192, 0, 2, 77];

fn with_contact() -> Application {
    app::testing::configure()
        .with_env("SITE_OWNER", "Pessoa Inventada")
        .with_env("CONTACT_EMAIL", "contato@example.com")
        .create()
}

/// This file holds a single test, so every line that is logged belongs to it.
#[laravel::test(app = with_contact)]
async fn no_answer_has_personal_data_and_no_log_has_a_question(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(BRUNO, "Bruno Quimera", "AC", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
    ]);
    let person = [("txtFornecedor", PERSON), ("txtCNPJCPF", SUPPLIER_CPF)];
    let mut expenses = vec![
        expense(ANA, "2023-05", "100.00", &person),
        expense(
            ANA,
            "2023-06",
            "200.00",
            &[("numSubCota", "998"), ("txtPassageiro", PASSENGER)],
        ),
        expense(
            BRUNO,
            "2023-06",
            "10.00",
            &[("txtCNPJCPF", COMPANY), ("txtFornecedor", "FULANO 12345678909")],
        ),
    ];
    expenses.extend((10..35).map(|number| expense(FIRST_DEPUTY + number, "2023-07", "10.00", &person)));
    publish(&app, &registry, &expenses).await;

    let logs = logs::Logs::default();
    tracing::subscriber::set_global_default(logs.clone()).unwrap();
    let mut answers = String::new();
    for (tool, arguments) in questions(ANA, BRUNO, COMPANY) {
        answers += &call(&app, tool, &arguments).await.text();
    }
    for subject in ["cota", "fontes", "correcao", "privacidade", "fornecedores", "limites"] {
        answers += &call(&app, "metodologia", &json!({"assunto": subject})).await.text();
    }
    for text in [PERSON, "fulana", SUPPLIER_CPF, "12345678909"] {
        let answer = call(&app, "buscar_fornecedores", &json!({"nome_ou_cnpj": text}))
            .await
            .text();
        assert!(!answer.contains("FULAN"), "{text}");
        answers += &answer;
    }
    for secret in [
        PERSON,
        "FULANO",
        PASSENGER,
        SUPPLIER_CPF,
        "12345678909",
        "123.456.789",
        "456.789",
        "@",
    ] {
        assert!(!answers.contains(secret), "{secret}");
    }

    // The secret questions, with everything that can go wrong.
    let question = "pergunta-secreta";
    for arguments in [
        json!({"nome": question}),
        json!({question: 1}),
        json!({"nome": question, "uf": question}),
    ] {
        for tool in ["buscar_deputados", "ranking", question] {
            call(&app, tool, &arguments).await;
        }
    }
    request(&app, format!("{{\"{question}"))
        .with_ip(VISITOR)
        .header("User-Agent", question)
        .await;
    // `src/config/logging.rs` drops the lines of the library.
    let logs = logs.text();
    let ours: Vec<_> = logs.lines().filter(|line| !line.starts_with("rmcp")).collect();
    assert!(ours.len() > 20, "{logs}");
    for line in ours {
        for secret in [question, "192.0.2.77", SUPPLIER_CPF, PASSENGER] {
            assert!(!line.contains(secret), "{line}");
        }
    }

    Ok(())
}
