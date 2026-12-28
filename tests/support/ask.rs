//! Invented deputies and companies for the questions, on top of [`crate::site`].
#![allow(dead_code)]

use app::services::ask::reply::Reply;
use app::services::ask::reply_to;
use app::services::site::version;
use laravel::Application;
use laravel::testing::prelude::json;
use serde_json::Value;

use crate::chamber::{FIRST_DEPUTY, Row};
use crate::site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

pub const LUCIANA: i32 = FIRST_DEPUTY + 3;
pub const ANA_EXEMPLO: i32 = FIRST_DEPUTY + 4;
pub const FIRST_DAVI: i32 = FIRST_DEPUTY + 5;
pub const KNOWN: &str = "11222333000181";
pub const FAMOUS: &str = "33444555000181";
pub const SMALL: &str = "22333444000181";

fn paid(deputy_id: i32, amount: &str, cnpj: &str, name: &str) -> Row {
    expense(
        deputy_id,
        "2023-07",
        amount,
        &[("txtCNPJCPF", cnpj), ("txtFornecedor", name)],
    )
}

/// 2023 is closed, and 2024 is settled until August. Carla only enters in 2024.
pub async fn publish_people(app: &Application) {
    let always = |id: i32, name: &str, state: &str, party: &str| {
        (id, deputy(id, name, state, &[(FEBRUARY, "Exercício", party)]))
    };
    let mut deputies = vec![
        always(ANA, "Ana Quimera", "AM", "AAA"),
        always(BRUNO, "Bruno Quimera", "BA", "BBB"),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Fictícia",
                "RJ",
                &[("2024-02-01T10:00", "Exercício", "AAA")],
            ),
        ),
        always(LUCIANA, "Luciana Amostra", "GO", "BBB"),
        always(ANA_EXEMPLO, "Ana Exemplo", "AM", "S.PART."),
    ];
    deputies.extend((0..6).map(|number| always(FIRST_DAVI + number, &format!("Davi Igual {number}"), "PR", "AAA")));

    let mut expenses = vec![
        expense(ANA, "2023-05", "1000.00", &[("numSubCota", "998")]),
        expense(ANA, "2023-06", "234.50", &[]),
        expense(BRUNO, "2023-06", "900.00", &[("numSubCota", "998")]),
        expense(LUCIANA, "2023-06", "300.00", &[]),
        expense(LUCIANA, "2024-05", "70.00", &[]),
        expense(ANA_EXEMPLO, "2023-06", "300.00", &[("numSubCota", "999")]),
        expense(CARLA, "2024-05", "80.00", &[]),
        expense(ANA, "2024-11", "7.00", &[]),
    ];
    for id in FIRST_DEPUTY + 20..FIRST_DEPUTY + 40 {
        expenses.push(paid(id, "20.00", KNOWN, "GRÁFICA CONHECIDA LTDA"));
        expenses.push(paid(id, "1.00", FAMOUS, "GRÁFICA FAMOSA"));
    }
    expenses.push(paid(FIRST_DEPUTY + 20, "5.00", KNOWN, "GRÁFICA CONHECIDA LTDA"));
    expenses.push(paid(FIRST_DEPUTY + 20, "3.00", SMALL, "GRÁFICA PEQUENA"));
    publish(app, &registry(&deputies), &expenses).await;
}

/// The reply to what the browser sends.
pub async fn answer(tool: &str, fields: Value) -> Reply {
    reply(tool, fields, false).await
}

/// The same, for who asked for a percentage or has just seen one.
pub async fn answer_expecting_share(tool: &str, fields: Value) -> Reply {
    reply(tool, fields, true).await
}

async fn reply(tool: &str, fields: Value, expects_share: bool) -> Reply {
    let mut interpretation = fields;
    interpretation["ferramenta"] = json!(tool);
    let version = version::current().await.unwrap().unwrap();

    reply_to(serde_json::from_value(interpretation).unwrap(), expects_share, &version).await
}

/// The same, with every space as a common one.
pub fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ")
}
