#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/sessions.rs"]
mod sessions;

use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::ingestion::{pipeline, snapshots};
use app::services::periods;
use app::services::suppliers::{self, Received};
use chamber::{EMAIL, FIRST_DEPUTY, Registry, Row, event, event_with, leader, listed, row, serve_with};
use cota_core::ranking::{Direction, MIN_EXERCISE_DAYS, Measure, rank};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

/// A person who only settles expenses of an older mandate.
const FORMER_DEPUTY: i32 = 800_001;
const SP_CENTS: i64 = 4_283_733;

fn at(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

fn expense(deputy_id: i32, month: &str, amount: &str, code: &str) -> Row {
    row(&[
        ("numAno", "2023"),
        ("ideCadastro", &deputy_id.to_string()),
        ("numMes", month),
        ("vlrDocumento", amount),
        ("vlrLiquido", amount),
        ("numSubCota", code),
    ])
}

/// Runs an ingestion of 2023 and returns how it ended.
async fn ingest(rows: &[Row], registry: &Registry) -> Run {
    let _http = serve_with(&[(2023, rows)], registry);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

async fn texts(sql: &'static str) -> Vec<String> {
    db::default_connection().unwrap().query(sql).select_as().await.unwrap()
}

async fn on_air() -> i64 {
    snapshots::current().await.unwrap().unwrap().id
}

#[laravel::test]
async fn each_month_has_its_days_quota_and_use(app: Application) -> laravel::Result<()> {
    at(&app, "2023-07-15T09:00:00Z");
    let _disk = storage::fake("local")?;
    let registry = Registry::default().with_events(&[
        ("2023-02-01T12:00", "Exercício"),
        ("2023-04-10T12:00", "Licença"),
        ("2023-06-30T12:00", "Exercício"),
    ]);
    let rows = [
        expense(FIRST_DEPUTY, "2", "100.10", "9"),
        expense(FIRST_DEPUTY, "2", "50.00", "998"),
        expense(FIRST_DEPUTY, "2", "1.00", "996"),
        expense(FIRST_DEPUTY, "3", "-20.00", "777"),
        expense(FIRST_DEPUTY, "5", "7.00", "3"),
        // January belongs to the previous legislature, and leaders aren't deputies.
        expense(FIRST_DEPUTY, "1", "999.00", "3"),
        row(&[("numAno", "2023"), ("ideCadastro", "")]),
    ];

    assert_eq!(ingest(&rows, &registry).await.status, RunStatus::Published);

    let april = (2 * SP_CENTS * 10 + 30) / 60;
    let june = (2 * SP_CENTS + 30) / 60;
    assert_eq!(
        texts(
            "SELECT concat_ws(' ', month, exercise_days, base_quota_cents, used_cents)
             FROM deputy_months WHERE deputy_id = 900001 ORDER BY month"
        )
        .await,
        [
            format!("2 28 {SP_CENTS} 15110"),
            format!("3 31 {SP_CENTS} -2000"),
            format!("4 10 {april} 0"),
            "5 0 0 700".into(),
            format!("6 1 {june} 0"),
            format!("7 31 {SP_CENTS} 0"),
        ]
    );
    assert_eq!(
        texts("SELECT concat_ws(' ', month, category, used_cents) FROM category_months ORDER BY month, category").await,
        [
            "2 air_travel 15010",
            "2 official_mission_travel 100",
            "3 other -2000",
            "5 fuel 700"
        ]
    );
    app.assert_database_has("snapshots", json!({ "settled_until": "2023-03-01" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn people_without_a_mandate_are_kept_apart(app: Application) -> laravel::Result<()> {
    at(&app, "2023-12-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [
        expense(FIRST_DEPUTY, "3", "10.00", "3"),
        expense(FORMER_DEPUTY, "3", "90000.00", "3"),
        expense(FORMER_DEPUTY, "4", "-5.00", "3"),
    ];

    let run = ingest(&rows, &Registry::default()).await;

    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(
        run.alerts,
        [Alert::WithoutExercise {
            deputies: vec![FORMER_DEPUTY]
        }]
    );
    app.assert_database_missing("deputies", json!({ "deputy_id": FORMER_DEPUTY }))
        .await;
    app.assert_database_has(
        "deputy_months",
        json!({ "deputy_id": FORMER_DEPUTY, "month": 3, "exercise_days": 0, "base_quota_cents": 0, "used_cents": 9_000_000 }),
    )
    .await;

    let uses = periods::uses(on_air().await, (2023, 2), (2023, 8)).await?;
    assert_eq!(uses.len(), 514);
    assert_eq!(uses.iter().filter(|person| person.is_deputy()).count(), 513);
    // The group that rankings and medians are made of.
    assert_eq!(
        uses.iter()
            .filter(|person| person.is_eligible(MIN_EXERCISE_DAYS))
            .count(),
        513
    );
    for measure in [Measure::QuotaShare, Measure::TotalUsed, Measure::MonthlyAverage] {
        let ranking = rank(&uses, measure, Direction::HighestUse, MIN_EXERCISE_DAYS);
        assert_eq!(ranking.len(), 513);
        assert_eq!(ranking[0].deputy_id, FIRST_DEPUTY);
    }

    Ok(())
}

#[laravel::test]
async fn the_total_of_a_year_has_every_deputy_of_the_legislature(app: Application) -> laravel::Result<()> {
    at(&app, "2023-12-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let registry =
        Registry::default().with_events(&[("2023-02-01T12:00", "Exercício"), ("2023-03-10T12:00", "Licença")]);
    let rows = [
        expense(FIRST_DEPUTY, "3", "10.00", "3"),
        expense(FIRST_DEPUTY, "5", "20.00", "3"),
        expense(FIRST_DEPUTY + 1, "5", "1.00", "3"),
        expense(FORMER_DEPUTY, "5", "500.00", "3"),
    ];
    ingest(&rows, &registry).await;
    let version = on_air().await;

    let legislature = periods::uses(version, (2023, 2), (2023, 8)).await?;
    let deputies = periods::deputies(&legislature);
    let mut total = 0;
    for (first, last, in_office) in [((2023, 2), (2023, 4), 513), ((2023, 5), (2023, 8), 512)] {
        let uses = periods::uses(version, first, last).await?;
        assert_eq!(periods::deputies(&uses).len(), in_office);
        total += periods::total_used_cents(&uses, &deputies);
    }

    assert_eq!(total, 3100);
    assert_eq!(total, periods::total_used_cents(&legislature, &deputies));

    Ok(())
}

#[laravel::test]
async fn a_newly_settled_month_makes_a_version(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (rows, registry) = ([expense(FIRST_DEPUTY, "3", "10.00", "3")], Registry::default());

    // March settles on 29 June.
    for (day, status) in [
        ("2023-06-27T09:00:00Z", RunStatus::Published),
        ("2023-06-28T09:00:00Z", RunStatus::Unchanged),
        ("2023-06-29T09:00:00Z", RunStatus::Published),
        ("2023-06-30T09:00:00Z", RunStatus::Unchanged),
    ] {
        at(&app, day);
        assert_eq!(ingest(&rows, &registry).await.status, status, "{day}");
    }

    app.assert_database_count("imports", 1).await;
    app.assert_database_count("registry_imports", 1).await;
    app.assert_database_count("snapshots", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_new_registry_or_quota_table_makes_a_version(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
    ingest(&rows, &Registry::default()).await;

    let registry =
        Registry::default().with_events(&[("2023-02-01T12:00", "Exercício"), ("2023-05-10T12:00", "Licença")]);
    assert_eq!(ingest(&rows, &registry).await.status, RunStatus::Published);
    assert_eq!(ingest(&rows, &registry).await.status, RunStatus::Unchanged);

    db::query!("UPDATE base_quotas SET monthly_cents = monthly_cents + 1 WHERE state = 'AC'")
        .update()
        .await?;
    assert_eq!(ingest(&rows, &registry).await.status, RunStatus::Published);
    app.assert_database_count("imports", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_failed_calculation_keeps_the_previous_version(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
    ingest(&rows, &Registry::default()).await;
    let version = on_air().await;
    let months = texts("SELECT count(*)::text FROM deputy_months").await;
    db::query!("UPDATE base_quotas SET valid_until = '2023-04-30' WHERE state = 'SP' AND valid_from < '2026-01-01'")
        .update()
        .await?;

    let run = ingest(&rows, &Registry::default()).await;

    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(run.reason.as_deref(), Some("SP has no base quota for 2023-05"));
    assert_eq!(on_air().await, version);
    app.assert_database_count("snapshots", 1).await;
    assert_eq!(texts("SELECT count(*)::text FROM deputy_months").await, months);

    Ok(())
}

#[laravel::test]
async fn an_incomplete_or_rejected_registry_is_never_published(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
    ingest(&rows, &Registry::default()).await;
    let version = on_air().await;
    let more = [rows[0].clone(), rows[0].clone()];

    // One deputy is on the list, but has no history.
    let mut registry = Registry::default();
    let extra = listed(FIRST_DEPUTY + 600, &[]);
    registry.deputy(FIRST_DEPUTY).listed.push(extra);
    let run = ingest(&more, &registry).await;
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(
        run.reason.as_deref(),
        Some("the Chamber answered the history of deputy 900601 with status 404")
    );

    let mut registry = Registry::default();
    registry
        .deputy(FIRST_DEPUTY)
        .events
        .push(event("2023-03-01T12:00", "Afastado"));
    let run = ingest(&more, &registry).await;
    assert_eq!(run.status, RunStatus::Rejected);
    assert_eq!(
        run.reason.as_deref(),
        Some("the registry was rejected: deputy 900001 has an event with an unknown situation")
    );

    assert_eq!(on_air().await, version);

    Ok(())
}

#[laravel::test]
async fn a_version_older_than_the_registry_is_replaced(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
    ingest(&rows, &Registry::of(514)).await;
    // As the first phase published it...
    db::query!("UPDATE snapshots SET registry_import_id = NULL, settled_until = NULL, base_quotas_sha256 = NULL")
        .update()
        .await?;

    let run = ingest(&rows, &Registry::of(513)).await;

    assert_eq!(run.status, RunStatus::Published);
    assert_eq!(run.alerts, []);

    Ok(())
}

#[laravel::test]
async fn cleanup_keeps_the_registries_of_three_versions(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];

    for day in 10..15 {
        let mut registry = Registry::default().with_events(&[
            ("2023-02-01T12:00", "Exercício"),
            (&format!("2023-05-{day}T12:00"), "Licença"),
        ]);
        let party = ("Partido Político", "INV");
        let role = leader(FIRST_DEPUTY, "Líder", party, ("2023-02-01", None));
        registry.1.leaders.push((57, role));
        let run = ingest(&rows, &registry).await;
        assert_eq!(run.status, RunStatus::Published);
        assert_eq!(run.alerts, []);
    }

    assert_eq!(
        texts("SELECT status FROM registry_imports ORDER BY id").await,
        ["pruned", "pruned", "ready", "ready", "ready"]
    );
    app.assert_database_count("deputies", 3 * 513).await;
    app.assert_database_count("deputy_events", 3 * 514).await;
    app.assert_database_count("deputy_terms", 3 * 513).await;
    app.assert_database_count("deputy_parties", 3 * 513).await;
    app.assert_database_count("deputy_roles", 3).await;
    app.assert_database_count("category_months", 3).await;
    app.assert_database_count("suppliers", 3).await;
    // Five months, and the first deputy left in May.
    app.assert_database_count("deputy_months", 3 * (513 * 5 - 1)).await;
    app.assert_database_empty("registry_parts").await;
    for original in texts("SELECT archive_path FROM registry_imports").await {
        disk.assert_exists(&original).await;
    }

    Ok(())
}

#[laravel::test]
async fn personal_data_never_reaches_the_calculation(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    registry.deputy(FIRST_DEPUTY).events = vec![event_with(
        "2023-02-01T12:00",
        "Exercício",
        &[("descricaoStatus", json!("Entrada 12345678909"))],
    )];
    ingest(&[expense(FIRST_DEPUTY, "3", "10.00", "3")], &registry).await;

    for text in texts(
        "SELECT string_agg(t::text, ' ') FROM deputy_events t
         UNION ALL SELECT string_agg(t::text, ' ') FROM deputies t
         UNION ALL SELECT string_agg(t::text, ' ') FROM deputy_months t
         UNION ALL SELECT string_agg(t::text, ' ') FROM suppliers t
         UNION ALL SELECT string_agg(t::text, ' ') FROM ingestion_runs t",
    )
    .await
    {
        assert!(!text.contains("12345678909") && !text.contains(EMAIL));
    }

    Ok(())
}

/// An expense of 2023 paid to this supplier.
fn paid(deputy_id: i32, month: &str, amount: &str, document: &str, name: &str) -> Row {
    let mut row = expense(deputy_id, month, amount, "3");
    for (column, value) in [("txtCNPJCPF", document), ("txtFornecedor", name)] {
        row.iter_mut().find(|(other, _)| *other == column).unwrap().1 = value.to_owned();
    }

    row
}

const COMPANY: &str = "11.222.333/0001-81";

#[laravel::test]
async fn suppliers_are_the_companies_that_deputies_paid(app: Application) -> laravel::Result<()> {
    at(&app, "2023-12-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [
        paid(FIRST_DEPUTY, "3", "10.00", COMPANY, "LOJA ANTIGA"),
        paid(FIRST_DEPUTY, "4", "5.00", COMPANY, "LOJA NOVA"),
        paid(FIRST_DEPUTY + 1, "4", "-2.00", COMPANY, "Loja Nova."),
        // October isn't settled, so it only gives the name...
        paid(FIRST_DEPUTY, "10", "70.00", COMPANY, "FULANA INVENTADA 12345678909"),
        paid(FIRST_DEPUTY, "10", "1.00", "12.abc.345/01DE-35", "SÓ PARCIAL"),
        // ...and none of these is a company that a deputy paid.
        paid(FIRST_DEPUTY, "3", "20.00", "123.456.789-09", "PESSOA INVENTADA"),
        paid(FIRST_DEPUTY, "3", "20.00", "00000000000006", "ESTRANGEIRA INVENTADA"),
        paid(FORMER_DEPUTY, "3", "20.00", "44555666000181", "SEM MANDATO"),
        paid(FIRST_DEPUTY, "1", "20.00", "55666777000181", "LEGISLATURA ANTERIOR"),
        row(&[
            ("numAno", "2023"),
            ("ideCadastro", ""),
            ("txtCNPJCPF", "66777888000181"),
        ]),
    ];

    assert_eq!(ingest(&rows, &Registry::default()).await.status, RunStatus::Published);

    assert_eq!(
        texts("SELECT concat_ws('|', cnpj, name, other_names, other_name_count) FROM suppliers ORDER BY cnpj").await,
        [
            r#"11222333000181|FULANA INVENTADA ***.456.789-**|["LOJA NOVA", "LOJA ANTIGA"]|2"#,
            "12ABC34501DE35|SÓ PARCIAL|[]|0",
        ]
    );
    assert_eq!(
        texts(
            "SELECT concat_ws(' ', cnpj, legislature, year, deputy_id, category, used_cents, entry_count)
             FROM supplier_totals ORDER BY deputy_id"
        )
        .await,
        [
            "11222333000181 57 2023 900001 fuel 1500 2",
            "11222333000181 57 2023 900002 fuel -200 1",
        ]
    );

    // The calculation only is fast when the database knows how many rows were just inserted.
    assert_eq!(
        texts(
            "SELECT relname || ' ' || (reltuples > 0) FROM pg_class
             WHERE oid IN ('suppliers'::regclass, 'deputy_terms'::regclass) ORDER BY 1"
        )
        .await,
        ["deputy_terms true", "suppliers true"]
    );

    let version = snapshots::current().await?.unwrap();
    let received = async |month| suppliers::received(&version, (2023, 2023), (2023, month)).await;
    let until = |used_cents, deputy_count, entry_count| {
        vec![Received {
            cnpj: "11222333000181".into(),
            used_cents,
            deputy_count,
            entry_count,
        }]
    };
    assert_eq!(received(12).await?, until(1300, 2, 3));
    assert_eq!(received(3).await?, until(1000, 1, 1));
    assert_eq!(received(2).await?, []);

    Ok(())
}

#[laravel::test]
async fn a_version_without_suppliers_is_replaced_once(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
    ingest(&rows, &Registry::default()).await;
    // As the third phase published it...
    for sql in [
        "DELETE FROM supplier_totals",
        "DELETE FROM suppliers",
        "UPDATE snapshots SET calculation = NULL",
    ] {
        db::default_connection()?.query(sql).statement().await?;
    }

    assert_eq!(ingest(&rows, &Registry::default()).await.status, RunStatus::Published);
    app.assert_database_count("suppliers", 1).await;
    assert_eq!(ingest(&rows, &Registry::default()).await.status, RunStatus::Unchanged);

    Ok(())
}

#[laravel::test]
async fn a_failure_in_the_suppliers_leaves_nothing_behind(app: Application) -> laravel::Result<()> {
    at(&app, "2023-12-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&[expense(FIRST_DEPUTY, "3", "10.00", "3")], &Registry::default()).await;
    let version = on_air().await;
    // The names are stored before the totals, which is where it fails...
    db::query!("ALTER TABLE supplier_totals ADD CONSTRAINT few_entries CHECK (entry_count < 2)")
        .statement()
        .await?;

    let rows = [
        expense(FIRST_DEPUTY, "3", "10.00", "3"),
        expense(FIRST_DEPUTY, "3", "20.00", "3"),
        paid(FIRST_DEPUTY, "3", "10.00", COMPANY, "LOJA NOVA"),
    ];
    let run = ingest(&rows, &Registry::default()).await;

    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(on_air().await, version);
    app.assert_database_count("snapshots", 1).await;
    app.assert_database_count("suppliers", 1).await;
    app.assert_database_count("supplier_totals", 1).await;

    Ok(())
}

#[laravel::test]
async fn attaching_a_year_never_builds_an_index(app: Application) -> laravel::Result<()> {
    at(&app, "2023-06-01T09:00:00Z");
    let _disk = storage::fake("local")?;
    ingest(&[expense(FIRST_DEPUTY, "3", "10.00", "3")], &Registry::default()).await;

    // An index of the parent that the new table didn't have would have been added to it...
    let count = |table: &'static str| async move {
        let sql = format!("SELECT count(*) FROM pg_indexes WHERE schemaname = current_schema() AND tablename {table}");
        db::default_connection()
            .unwrap()
            .query(db::AssertSqlSafe(sql))
            .select_one_as::<i64>()
            .await
            .unwrap()
    };
    assert_eq!(count("= 'expenses'").await, Some(3));
    assert_eq!(count("LIKE 'expenses\\_%'").await, Some(3));
    // ...and the importer's three would stay detached from the parent's.
    let attached: Vec<String> = texts(
        "SELECT child.relname::text FROM pg_inherits
         JOIN pg_class child ON child.oid = inhrelid AND child.relkind = 'i'
         JOIN pg_class parent ON parent.oid = inhparent AND parent.relname LIKE 'expenses%'",
    )
    .await;
    assert_eq!(attached.len(), 3, "{attached:?}");

    Ok(())
}

/// Uses a real queue, because only a worker repeats jobs and moves a chain forward.
#[tokio::test]
async fn a_repeated_list_job_runs_each_part_once_before_the_registry_closes() {
    let app = sessions::committed_app_with("registry_chain", &[("QUEUE_CONNECTION", "database")]).await;
    at(&app, "2023-06-01T09:00:00Z");

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let rows = [expense(FIRST_DEPUTY, "3", "10.00", "3")];
        {
            // The list fails in the first attempt, after all the attempts of the client...
            let failing = client::fake().with("*/deputados?*", 503);
            let _http = Registry::default().serve(failing.with(&chamber::url(2023), chamber::file(&rows)));
            pipeline::start(None).await.unwrap();
            app.command("queue:work --stop-when-empty").await.assert_successful();
        }
        assert_eq!(runs::last().await.unwrap().unwrap().status, RunStatus::Running);
        app.assert_database_empty("registry_parts").await;

        // ...and works in the second.
        app.travel(laravel::time::ToSpan::minutes(2));
        let http = serve_with(&[(2023, &rows)], &Registry::default());
        app.command("queue:work --stop-when-empty").await.assert_successful();

        let run = runs::last().await.unwrap().unwrap();
        assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
        let histories = http
            .sent()
            .iter()
            .filter(|request| request.url().ends_with("/historico"))
            .count();
        assert_eq!(histories, 513);
        http.assert_sent_count(513 + 1 + 4);
        app.assert_database_empty("jobs").await;
        app.assert_database_empty("failed_jobs").await;
    })
    .await;
}
