//! The first days of the 58th legislature, with invented data.

#[path = "support/chamber.rs"]
mod chamber;

use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::ingestion::{pipeline, snapshots};
use app::services::periods;
use chamber::{Deputy, FIRST_DEPUTY, Registry, Row, event, event_with, file, listed, row, url};
use cota_core::ranking::{Direction, MIN_EXERCISE_DAYS, Measure, rank};
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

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
    ingest_through(client::fake(), app, time, count, registry).await
}

/// The same, with some answers already faked.
async fn ingest_through(http: HttpFake, app: &Application, time: &str, count: usize, registry: &Registry) -> Run {
    app.travel_to(time.parse::<Timestamp>().unwrap());
    let http = YEARS.into_iter().fold(http, |http, year| {
        let rows = vec![january(year); if year == 2027 { count } else { 200 }];

        http.with(&url(year), file(&rows))
    });
    let _http = registry.serve(http);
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

/// As if the new table had the same amounts. What happens without one is in `quota_table_turnover`.
async fn cover_february() -> laravel::Result<()> {
    db::query!("UPDATE base_quotas SET valid_until = NULL WHERE valid_from = '2026-03-01'")
        .update()
        .await?;

    Ok(())
}

#[laravel::test]
async fn a_new_legislature_is_published_while_deputies_take_office(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    cover_february().await?;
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

#[laravel::test]
async fn the_new_list_may_be_empty_only_in_the_first_month(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    cover_february().await?;
    ingest(&app, "2027-01-30T09:00:00Z", 200, &Registry::default()).await;

    for (time, count, last_day) in [
        ("2027-02-01T09:00:00Z", 201, "2027-02-01"),
        ("2027-02-28T09:00:00Z", 202, "2027-02-28"),
    ] {
        let run = ingest(&app, time, count, &ended()).await;

        assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
        assert_eq!(
            run.alerts,
            [
                Alert::UnusualSeats {
                    days: vec![("2027-02-01".into(), last_day.into())],
                    fewest: 0,
                    most: 0,
                },
                Alert::EmptyList { legislature: 58 },
            ]
        );
        assert_eq!(snapshots::current_totals(2027).await?.unwrap().rows, count as i32);
    }

    let run = ingest(&app, "2027-03-01T09:00:00Z", 203, &ended()).await;
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(
        run.reason.as_deref(),
        Some("the registry is incomplete: the list of legislature 58 is empty")
    );
    assert_eq!(snapshots::current_totals(2027).await?.unwrap().rows, 202);

    Ok(())
}

#[laravel::test]
async fn a_failed_answer_is_never_an_empty_list(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    ingest(&app, "2027-01-30T09:00:00Z", 200, &Registry::default()).await;
    let list = |legislature: i32| format!("*/deputados?idLegislatura={legislature}&*");

    type Failure<'a> = &'a dyn Fn(HttpFake) -> HttpFake;
    let cases: [(Failure, &str); 5] = [
        (
            &|http| http.with(&list(58), client::failed_connection()),
            "the connection to the Chamber failed for the list of legislature 58",
        ),
        (
            &|http| http.with(&list(58), 503),
            "the Chamber answered the list of legislature 58 with status 503",
        ),
        (
            &|http| http.with(&list(58), 404),
            "the Chamber answered the list of legislature 58 with status 404",
        ),
        (
            &|http| http.with(&list(58), json!({ "erro": "invented" })),
            "the Chamber's answer to the list of legislature 58 doesn't have the expected format",
        ),
        (
            &|http| http.with(&list(57), json!({ "dados": [], "links": [] })),
            "the registry is incomplete: the list of legislature 57 is empty",
        ),
    ];
    for (fail, reason) in cases {
        let run = ingest_through(fail(client::fake()), &app, "2027-02-03T09:00:00Z", 201, &ended()).await;

        assert_eq!((run.status, run.reason.as_deref()), (RunStatus::Failed, Some(reason)));
    }
    assert_eq!(snapshots::current_totals(2027).await?.unwrap().rows, 200);

    Ok(())
}

#[laravel::test]
async fn a_listed_deputy_without_events_uses_the_name_of_the_list(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    ingest(&app, "2027-01-30T09:00:00Z", 200, &Registry::default()).await;
    let id = FIRST_DEPUTY + 600;
    let with_name = |name: serde_json::Value| {
        let mut registry = ended();
        let row = listed(id, &[("idLegislatura", json!(58)), ("nome", name)]);
        let deputy = Deputy {
            listed: vec![row],
            events: Vec::new(),
        };
        registry.0.insert(id, deputy);

        registry
    };

    for name in [json!(null), json!(" ")] {
        let run = ingest(&app, "2027-02-03T09:00:00Z", 201, &with_name(name)).await;
        assert_eq!(run.status, RunStatus::Rejected);
        assert_eq!(
            run.reason.as_deref(),
            Some("the registry was rejected: deputy 900601 has no name")
        );
    }

    let run = ingest(&app, "2027-02-03T09:00:00Z", 201, &with_name(json!("Eleita Inventada"))).await;
    assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
    app.assert_database_has("deputies", json!({ "deputy_id": id, "name": "Eleita Inventada" }))
        .await;
    app.assert_database_missing("deputy_terms", json!({ "deputy_id": id }))
        .await;
    let version = snapshots::current().await?.unwrap();
    let uses = periods::uses(version.id, (2027, 2), (2027, 2)).await?;
    assert!(!periods::deputies(&uses).contains(&id));
    assert!(rank(&uses, Measure::QuotaShare, Direction::HighestUse, MIN_EXERCISE_DAYS).is_empty());

    Ok(())
}
