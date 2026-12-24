//! Publishes invented deputies for the tests of the public pages.
#![allow(dead_code)]

use app::services::ingestion::pipeline;
use app::services::ingestion::runs::{self, Run, RunStatus};
use laravel::Application;
use laravel::testing::prelude::json;
use laravel::time::Timestamp;

use crate::chamber::{Deputy, FIRST_DEPUTY, Registry, Row, event_with, listed, row, serve_with};

/// 2023 is closed on this day, and 2024 is settled until August.
pub const TODAY: &str = "2024-12-24T09:00:00Z";
pub const FEBRUARY: &str = "2023-02-01T12:00";

pub const ANA: i32 = FIRST_DEPUTY;
pub const BRUNO: i32 = FIRST_DEPUTY + 1;
pub const CARLA: i32 = FIRST_DEPUTY + 2;

/// A deputy with this name, state and events, each with its time, situation and party.
pub fn deputy(id: i32, name: &str, state: &str, events: &[(&str, &str, &str)]) -> Deputy {
    Deputy {
        listed: vec![listed(id, &[("nome", json!(name)), ("siglaUf", json!(state))])],
        events: events
            .iter()
            .map(|(time, situation, party)| {
                let changes = [
                    ("nomeEleitoral", json!(name.to_uppercase())),
                    ("siglaUf", json!(state)),
                    ("siglaPartido", json!(party)),
                ];

                event_with(time, situation, &changes)
            })
            .collect(),
    }
}

/// The default registry with these deputies in it. The other ones keep the seats filled.
pub fn registry(deputies: &[(i32, Deputy)]) -> Registry {
    let mut registry = Registry::default();
    registry.0.extend(deputies.iter().cloned());

    registry
}

/// An expense in a month such as `2023-05`.
pub fn expense(deputy_id: i32, month: &str, amount: &str, changes: &[(&'static str, &str)]) -> Row {
    let (year, number) = month.split_once('-').unwrap();
    let (deputy_id, number) = (deputy_id.to_string(), number.trim_start_matches('0').to_owned());
    let date = format!("{month}-10T00:00:00");
    let mut values = vec![
        ("numAno", year),
        ("numMes", &number),
        ("ideCadastro", &deputy_id),
        ("vlrDocumento", amount),
        ("vlrLiquido", amount),
        ("datEmissao", &date),
    ];
    values.extend(changes);

    row(&values)
}

/// Runs an ingestion with these expenses of 2023 and 2024.
pub async fn ingest(app: &Application, time: &str, registry: &Registry, expenses: &[Row]) -> Run {
    app.travel_to(time.parse::<Timestamp>().unwrap());
    let of = |year: &str| -> Vec<Row> {
        let is_from = |row: &&Row| row.iter().any(|(column, value)| *column == "numAno" && value == year);
        let rows: Vec<_> = expenses.iter().filter(is_from).cloned().collect();
        // A year is never empty, and party leaders belong to no deputy.
        if rows.is_empty() {
            vec![row(&[("numAno", year), ("ideCadastro", "")])]
        } else {
            rows
        }
    };
    let _http = serve_with(&[(2023, &of("2023")), (2024, &of("2024"))], registry);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

/// Puts a version with these data on the air.
pub async fn publish(app: &Application, registry: &Registry, expenses: &[Row]) {
    let run = ingest(app, TODAY, registry, expenses).await;

    assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
}
