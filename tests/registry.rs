#[path = "support/chamber.rs"]
mod chamber;

use std::io::Write;
use std::process::{Command, Stdio};

use app::jobs::registry::{CloseRegistry, CollectHistories, CollectRoles, ListDeputies};
use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::registry::errors::RegistryError;
use app::services::registry::importer::archive_path;
use app::support::gzip;
use chamber::{
    BIRTH, DEPUTY_CPF, Deputy, EMAIL, FIRST_DEPUTY, Registry, SUPPLIER_CPF, event, event_with, listed, serve_with,
};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

type FourParts = (CollectHistories, CollectHistories, CollectHistories, CollectHistories);

/// Collects the registry in a run of its own, and returns the run's import.
async fn collect(app: &Application, registry: &Registry) -> i64 {
    let run = collect_run(app, registry).await;
    app.assert_database_has(
        "registry_imports",
        json!({ "id": run.registry_import_id, "status": "ready" }),
    )
    .await;

    run.registry_import_id.unwrap()
}

/// Collects the registry in a run of its own, which may reject it.
async fn collect_run(app: &Application, registry: &Registry) -> Run {
    let _http = serve_with(&[], registry);
    let run_id = runs::start(None).await.unwrap().unwrap();
    app.job(ListDeputies { run_id }).await.assert_succeeded();
    for part in 1..=registry.0.len().div_ceil(150) as i32 {
        app.job(CollectHistories { run_id, part }).await.assert_succeeded();
    }
    app.job(CollectRoles { run_id }).await.assert_succeeded();
    app.job(CloseRegistry { run_id }).await;
    runs::finish(run_id, RunStatus::Unchanged, None).await.unwrap();

    runs::find(run_id).await.unwrap()
}

async fn assert_rejected(app: &Application, registry: &Registry, reason: &str) {
    let run = collect_run(app, registry).await;

    assert_eq!(run.registry_import_id, None, "{reason}");
    app.assert_database_has("registry_imports", json!({ "status": "rejected", "reason": reason }))
        .await;
}

/// Puts a version on the air with this registry, settled until April 2023, when the first deputy
/// has these days in office.
async fn publish(run_id: i64, registry_import_id: Option<i64>, april: i16) {
    let snapshot_id: Option<i64> = db::query!(
        "INSERT INTO snapshots (run_id, published_at, registry_import_id, settled_until, calculated_on)
         VALUES ({run_id}, now(), {registry_import_id}, '2023-04-01', now()::date) RETURNING id"
    )
    .insert_returning_id()
    .await
    .unwrap();
    db::query!("UPDATE current_snapshot SET snapshot_id = {snapshot_id}")
        .update()
        .await
        .unwrap();
    db::query!(
        "INSERT INTO deputy_months
         SELECT {snapshot_id}, deputy_id, 2023, month, CASE month WHEN 2 THEN 28 WHEN 3 THEN 31
                    ELSE CASE deputy_id WHEN 900001 THEN {april} ELSE 30 END END, 0, 0
         FROM generate_series(900001, 900513) deputy_id, generate_series(2, 4) month"
    )
    .insert()
    .await
    .unwrap();
}

fn in_june_2023(app: &Application) {
    app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
}

async fn texts(sql: &'static str) -> Vec<String> {
    db::default_connection().unwrap().query(sql).select_as().await.unwrap()
}

#[laravel::test]
async fn a_registry_is_stored_with_terms_and_parties(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let mut registry = Registry::of(513);
    let deputy = registry.deputy(FIRST_DEPUTY);
    // The list repeats a deputy for each party...
    deputy
        .listed
        .push(listed(FIRST_DEPUTY, &[("siglaPartido", json!("OUT"))]));
    deputy.listed.push(listed(FIRST_DEPUTY, &[]));
    deputy.events = vec![
        event_with(
            "2024-03-05T10:00",
            "",
            &[("situacao", json!(null)), ("siglaPartido", json!("OUT"))],
        ),
        event("2023-05-10T09:00", "Licença"),
        event("2023-02-01T12:00", "Exercício"),
        event_with("2023-02-01T00:00", "", &[("situacao", json!(null))]),
        // Older legislatures have situations the rules don't describe.
        event_with("2020-05-10T09:00", "Afastado", &[("idLegislatura", json!(56))]),
        event_with(
            "2023-06-01T09:00",
            "Exercício",
            &[("nomeEleitoral", json!("  DEPUTADA INVENTADA "))],
        ),
    ];

    let import_id = collect(&app, &registry).await;

    app.assert_database_count("deputies", 513).await;
    app.assert_database_count("deputy_events", 512 + 5).await;
    app.assert_database_has(
        "registry_imports",
        json!({ "id": import_id, "status": "ready", "deputy_count": 513, "event_count": 517 }),
    )
    .await;
    app.assert_database_has(
        "deputies",
        json!({ "deputy_id": FIRST_DEPUTY, "name": "Deputada Inventada", "photo_url": "https://example.com/900001.jpg" }),
    )
    .await;
    assert_eq!(
        texts(
            "SELECT concat_ws(' ', legislature, position, state, first_day, coalesce(last_day::text, 'open'))
             FROM deputy_terms WHERE deputy_id = 900001 ORDER BY position"
        )
        .await,
        ["57 1 SP 2023-02-01 2023-05-10", "57 2 SP 2023-06-01 open"]
    );
    assert_eq!(
        texts(
            "SELECT concat_ws(' ', party, first_day, coalesce(last_day::text, 'open'))
             FROM deputy_parties WHERE deputy_id = 900001 ORDER BY first_day"
        )
        .await,
        ["INV 2023-02-01 2024-03-04", "OUT 2024-03-05 open"]
    );
    disk.assert_exists(&texts("SELECT archive_path FROM registry_imports").await[0])
        .await;

    Ok(())
}

#[laravel::test]
async fn equal_data_in_another_order_reuses_the_import(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    registry.deputy(FIRST_DEPUTY).events = vec![
        event("2023-02-01T12:00", "Exercício"),
        event("2023-02-01T12:00", "CONVOCADO"),
        event("2023-04-01T12:00", "Licença"),
    ];
    registry.deputy(FIRST_DEPUTY).listed = vec![
        listed(FIRST_DEPUTY, &[]),
        listed(FIRST_DEPUTY, &[("siglaPartido", json!("OUT"))]),
    ];
    let first = collect(&app, &registry).await;

    registry.deputy(FIRST_DEPUTY).events.reverse();
    registry.deputy(FIRST_DEPUTY).listed.reverse();
    assert_eq!(collect(&app, &registry).await, first);

    registry.deputy(FIRST_DEPUTY).events.pop();
    assert_ne!(collect(&app, &registry).await, first);
    app.assert_database_count("registry_imports", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_repeated_list_never_duplicates_the_parts(app: Application) -> laravel::Result<()> {
    let run_id = runs::start(None).await?.unwrap();
    {
        let _http = client::fake().with("*", 503);
        let failed = app.job(ListDeputies { run_id }).await;
        failed.assert_failed();
    }
    app.assert_database_empty("registry_parts").await;

    let http = serve_with(&[], &Registry::default());
    for attempt in [2, 3] {
        app.job(ListDeputies { run_id })
            .attempt(attempt)
            .await
            .assert_succeeded()
            .assert_chained::<FourParts>();
    }

    // The second time uses the stored list.
    http.assert_sent_count(1);
    app.assert_database_count("registry_parts", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_repeated_part_is_collected_once(app: Application) -> laravel::Result<()> {
    let http = serve_with(&[], &Registry::of(151));
    let run_id = runs::start(None).await?.unwrap();
    app.job(ListDeputies { run_id }).await.assert_succeeded();

    for part in [1, 1, 2] {
        app.job(CollectHistories { run_id, part }).await.assert_succeeded();
    }

    http.assert_sent_count(1 + 151);
    app.assert_database_count("registry_parts", 3).await;

    Ok(())
}

#[laravel::test]
async fn a_deputy_without_an_answer_stops_the_collection(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let last = FIRST_DEPUTY + 512;
    let _http = Registry::default().serve(client::fake().with(&format!("*/{last}/historico"), 503));
    let run_id = runs::start(None).await?.unwrap();
    app.job(ListDeputies { run_id }).await.assert_succeeded();
    for part in 1..=3 {
        app.job(CollectHistories { run_id, part }).await.assert_succeeded();
    }

    let result = app.job(CollectHistories { run_id, part: 4 }).await;
    assert_eq!(
        result.error().unwrap().to_string(),
        format!("the Chamber answered the history of deputy {last} with status 503")
    );
    app.job(CloseRegistry { run_id })
        .await
        .assert_failed_with::<RegistryError>();

    app.assert_database_empty("registry_imports").await;
    assert_eq!(runs::find(run_id).await?.registry_import_id, None);

    Ok(())
}

#[laravel::test]
async fn passing_failures_are_repeated_and_others_are_not(app: Application) -> laravel::Result<()> {
    let run_id = runs::start(None).await?.unwrap();
    let list = json!({ "dados": [listed(FIRST_DEPUTY, &[])], "links": [] });
    {
        let http = client::fake().with(
            "*",
            client::sequence()
                .push(client::failed_connection())
                .push(client::response().status(429).header("retry-after", "1"))
                .push(502)
                .push(list),
        );
        app.job(ListDeputies { run_id }).await.assert_succeeded();
        http.assert_sent_count(4);
        http.assert_sent(|request| {
            request
                .header("user-agent")
                .is_some_and(|agent| agent == "LinceuParlamentar (+https://github.com/franciscorjr/cota-aberta)")
        });
    }

    let http = client::fake().with("*", 403);
    app.job(CollectHistories { run_id, part: 1 })
        .await
        .assert_failed_with::<RegistryError>();
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn only_the_expected_resources_are_requested(app: Application) -> laravel::Result<()> {
    let http = serve_with(&[], &Registry::of(3));
    let run_id = runs::start(None).await?.unwrap();
    app.job(ListDeputies { run_id }).await.assert_succeeded();
    app.job(CollectHistories { run_id, part: 1 }).await.assert_succeeded();

    http.assert_sent_count(4);
    app.job(CollectRoles { run_id }).await.assert_succeeded();
    http.assert_sent_count(4 + 4);
    http.assert_not_sent(|request| {
        ![
            "/deputados?",
            "/historico",
            "/lideres?",
            "/mesa",
            "/orgaos?",
            "/orgaosDeputados-L57.json",
        ]
        .iter()
        .any(|part| request.url().contains(part))
    });

    Ok(())
}

#[laravel::test]
async fn personal_data_never_reaches_the_tables_or_the_archive(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    registry.deputy(FIRST_DEPUTY).events = vec![event_with(
        "2023-02-01T12:00",
        "Exercício",
        &[
            ("descricaoStatus", json!(format!("Entrada {SUPPLIER_CPF}"))),
            ("nomeEleitoral", json!("FULANA 123.456.789-09")),
        ],
    )];

    collect(&app, &registry).await;

    let path = archive_path(&texts("SELECT sha256 FROM registry_imports").await[0]);
    let archived = gunzip(&storage::get(&path).await?);
    let mut stored = texts("SELECT content FROM registry_parts").await;
    stored.extend(texts("SELECT t::text FROM deputies t").await);
    stored.extend(texts("SELECT t::text FROM deputy_events t").await);
    stored.push(archived.clone());
    assert!(archived.contains("Deputada Inventada"));
    for text in &stored {
        for secret in [
            EMAIL,
            BIRTH,
            DEPUTY_CPF,
            SUPPLIER_CPF,
            "123.456.789",
            "dataNascimento",
            "email",
            "cpf",
        ] {
            assert!(!text.contains(secret), "{secret}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn each_rule_rejects_the_registry(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let entry = "2023-02-01T12:00";
    let with = |change: &dyn Fn(&mut Deputy)| {
        let mut registry = Registry::default();
        change(registry.deputy(FIRST_DEPUTY));

        registry
    };

    for (registry, reason) in [
        (
            with(&|deputy| deputy.events.push(event("2023-03-01T12:00", "Afastado"))),
            "deputy 900001 has an event with an unknown situation",
        ),
        (
            with(&|deputy| deputy.events = vec![event_with(entry, "Exercício", &[("nomeEleitoral", json!(" "))])]),
            "deputy 900001 has no name",
        ),
        (
            with(&|deputy| deputy.listed = vec![listed(FIRST_DEPUTY, &[("siglaUf", json!(null))])]),
            "deputy 900001 has no state",
        ),
        (
            with(&|deputy| deputy.listed.push(listed(FIRST_DEPUTY, &[("siglaUf", json!("RJ"))]))),
            "deputy 900001 has more than one state in a legislature",
        ),
        (
            with(&|deputy| deputy.events = vec![event_with(entry, "Exercício", &[("siglaUf", json!("RJ"))])]),
            "deputy 900001 has more than one state in a legislature",
        ),
        (
            Registry::of(494),
            "494 deputies were in office on 2023-02-01, outside 495 to 516",
        ),
        (
            Registry::of(517),
            "517 deputies were in office on 2023-02-01, outside 495 to 516",
        ),
    ] {
        assert_rejected(&app, &registry, reason).await;
    }

    Ok(())
}

#[laravel::test]
async fn unusual_seats_in_open_months_only_raise_an_alert(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    for id in FIRST_DEPUTY..FIRST_DEPUTY + 19 {
        registry.deputy(id).events.extend([
            event("2023-05-10T10:00", "Licença"),
            event("2023-05-12T10:00", "Exercício"),
        ]);
    }
    for id in FIRST_DEPUTY..FIRST_DEPUTY + 30 {
        registry.deputy(id).events.push(event("2023-06-01T08:00", "Licença"));
    }

    let run = collect_run(&app, &registry).await;

    assert!(run.registry_import_id.is_some());
    assert_eq!(
        run.alerts.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["from 483 to 494 deputies in office on 2023-05-10 to 2023-05-11, 2023-06-01, in months that aren't settled"]
    );

    // The same days are an error once the month is settled.
    app.travel_to("2023-08-29T09:00:00Z".parse::<Timestamp>().unwrap());
    let reason = "494 deputies were in office on 2023-05-10, outside 495 to 516";
    assert_rejected(&app, &registry, reason).await;

    Ok(())
}

#[laravel::test]
async fn seats_that_change_hands_are_counted_once(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::of(526);
    // Ten deputies leave on the day their substitutes enter, so 523 were in office at some time.
    for id in FIRST_DEPUTY..FIRST_DEPUTY + 10 {
        registry.deputy(id).events.push(event("2023-05-10T10:00", "Licença"));
        registry.deputy(id + 513).events = vec![event("2023-05-10T11:00", "Exercício")];
    }
    for id in FIRST_DEPUTY + 523..FIRST_DEPUTY + 526 {
        registry.deputy(id).events = vec![event("2023-02-01T12:00", "SUPLENCIA")];
    }

    collect(&app, &registry).await;

    Ok(())
}

#[laravel::test]
async fn a_published_deputy_can_never_disappear(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let run = collect_run(&app, &Registry::default()).await;

    // The version on the air has no registry yet, so there is nothing to compare...
    publish(run.id, None, 30).await;
    collect(&app, &Registry::of(512)).await;

    publish(run.id, run.registry_import_id, 30).await;
    assert_rejected(
        &app,
        &Registry::of(512),
        "deputies of the published version are missing: [900513]",
    )
    .await;
    let mut registry = Registry::of(514);
    registry.deputy(FIRST_DEPUTY + 513).events = vec![event("2023-05-10T10:00", "Exercício")];
    assert_eq!(collect_run(&app, &registry).await.alerts, []);

    Ok(())
}

#[laravel::test]
async fn a_change_in_settled_days_is_reported(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let run = collect_run(&app, &Registry::default()).await;
    assert_eq!(run.alerts, []);

    publish(run.id, run.registry_import_id, 29).await;
    let changed = collect_run(&app, &Registry::default()).await;
    assert_eq!(
        changed.alerts,
        [Alert::SettledDaysChanged {
            deputies: vec![FIRST_DEPUTY]
        }]
    );

    // May isn't settled yet.
    publish(run.id, run.registry_import_id, 30).await;
    let mut registry = Registry::default();
    registry
        .deputy(FIRST_DEPUTY)
        .events
        .push(event("2023-05-10T10:00", "VACANCIA"));
    assert_eq!(collect_run(&app, &registry).await.alerts, []);

    Ok(())
}

#[laravel::test]
async fn a_health_leave_that_starts_in_office_is_reported(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let description = "Saída - Afastamento com prazo determinado - Licença para Tratamento de Saúde";
    let mut registry = Registry::default();
    registry.deputy(FIRST_DEPUTY).events.push(event_with(
        "2023-05-10T10:00",
        "Licença",
        &[("descricaoStatus", json!(description))],
    ));

    let run = collect_run(&app, &registry).await;

    assert_eq!(
        run.alerts,
        [Alert::HealthLeave {
            deputies: vec![FIRST_DEPUTY]
        }]
    );
    app.assert_database_has("deputy_terms", json!({ "deputy_id": FIRST_DEPUTY, "last_day": null }))
        .await;

    Ok(())
}

fn gunzip(content: &[u8]) -> String {
    let mut process = Command::new("gunzip")
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    process.stdin.take().unwrap().write_all(content).unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success());

    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn gzip_files_open_with_the_standard_tool() {
    for content in ["", "conteúdo", &"repetido ".repeat(10_000)] {
        let compressed = gzip(content.as_bytes()).unwrap();

        assert_eq!(gunzip(&compressed), content);
        assert_eq!(compressed, gzip(content.as_bytes()).unwrap());
    }
}
