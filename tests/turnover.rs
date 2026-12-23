//! The first days of the 58th legislature, with invented data.

#[path = "support/chamber.rs"]
mod chamber;

use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::ingestion::{pipeline, snapshots};
use chamber::{Deputy, FIRST_DEPUTY, Registry, Row, event, event_with, listed, row, serve_with};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const YEARS: [i32; 5] = [2023, 2024, 2025, 2026, 2027];

/// An expense of January, the last month of the 57th in 2027.
fn january(year: i32) -> Row {
    row(&[
        ("numAno", &year.to_string()),
        ("ideCadastro", "900001"),
        ("numMes", if year == 2023 { "2" } else { "1" }),
    ])
}

/// Runs an ingestion where 2027 has this many rows.
async fn ingest(app: &Application, time: &str, count: usize, registry: &Registry) -> Run {
    app.travel_to(time.parse::<Timestamp>().unwrap());
    let files = YEARS.map(|year| (year, vec![january(year); if year == 2027 { count } else { 200 }]));
    let files = files.each_ref().map(|(year, rows)| (*year, rows.as_slice()));
    let _http = serve_with(&files, registry);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

/// Every deputy of the 57th leaves on its last day.
fn ended() -> Registry {
    let mut registry = Registry::default();
    for deputy in registry.0.values_mut() {
        deputy.events.push(event("2027-01-31T23:59", "FIM_MANDATO"));
    }

    registry
}

/// Lists a deputy in the 58th, whether new or re-elected, with the event that opens each history.
fn elect(registry: &mut Registry, id: i32, state: &str) {
    let changes = [("idLegislatura", json!(58)), ("siglaUf", json!(state))];
    let deputy = registry.0.entry(id).or_insert_with(|| Deputy {
        listed: Vec::new(),
        events: Vec::new(),
    });
    deputy.listed.push(listed(id, &changes));
    let [legislature, state] = changes;
    deputy.events.push(event_with(
        "2027-02-01T00:00",
        "",
        &[legislature, state, ("situacao", json!(null))],
    ));
}

#[laravel::test]
async fn a_new_legislature_is_published_while_deputies_take_office(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let before = ingest(&app, "2027-01-30T09:00:00Z", 200, &Registry::default()).await;
    assert_eq!((before.status, before.alerts.len()), (RunStatus::Published, 0));
    let mut registry = ended();
    // Forty are listed, thirteen of them re-elected, and thirty took office. One changed states.
    for id in FIRST_DEPUTY + 500..FIRST_DEPUTY + 540 {
        let state = if id == FIRST_DEPUTY + 500 { "RJ" } else { "SP" };
        elect(&mut registry, id, state);
        if id < FIRST_DEPUTY + 530 {
            registry.deputy(id).events.push(event_with(
                "2027-02-01T12:00",
                "Exercício",
                &[("idLegislatura", json!(58)), ("siglaUf", json!(state))],
            ));
        }
    }

    let run = ingest(&app, "2027-02-03T09:00:00Z", 201, &registry).await;

    assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
    assert_eq!(
        run.alerts,
        [Alert::UnusualSeats {
            days: vec![("2027-02-01".into(), "2027-02-03".into())],
            fewest: 30,
            most: 30,
        }]
    );
    assert_eq!(snapshots::current_totals(2027).await?.unwrap().rows, 201);
    // The re-elected deputy has both months, and the others only their own legislature's.
    for (deputy_id, month, exercise_days) in [
        (FIRST_DEPUTY, 1, 31),
        (FIRST_DEPUTY + 500, 1, 31),
        (FIRST_DEPUTY + 500, 2, 28),
        (FIRST_DEPUTY + 529, 2, 28),
    ] {
        app.assert_database_has(
            "deputy_months",
            json!({ "deputy_id": deputy_id, "year": 2027, "month": month, "exercise_days": exercise_days }),
        )
        .await;
    }
    app.assert_database_missing(
        "deputy_months",
        json!({ "deputy_id": FIRST_DEPUTY, "year": 2027, "month": 2 }),
    )
    .await;

    Ok(())
}
