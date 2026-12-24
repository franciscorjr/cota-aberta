#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/sessions.rs"]
mod sessions;

use app::jobs::registry::{CloseRegistry, CollectHistories, CollectRoles, ListDeputies};
use app::services::ingestion::pipeline;
use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::registry::errors::RegistryError;
use chamber::{COMMITTEE, FIRST_DEPUTY, Registry, board, leader, member, serve_with};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, storage};

const PARTY: (&str, &str) = ("Partido Político", "INV");
const START: &str = "2023-02-01";

fn in_june_2023(app: &Application) {
    app.travel_to("2023-06-01T09:00:00Z".parse::<Timestamp>().unwrap());
}

/// Collects the registry in a run of its own.
async fn collect(app: &Application, registry: &Registry) -> Run {
    let _http = serve_with(&[], registry);
    let run_id = runs::start(None).await.unwrap().unwrap();
    app.job(ListDeputies { run_id }).await.assert_succeeded();
    for part in 1..=4 {
        app.job(CollectHistories { run_id, part }).await.assert_succeeded();
    }
    for _ in 0..2 {
        app.job(CollectRoles { run_id }).await.assert_succeeded();
    }
    app.job(CloseRegistry { run_id }).await.assert_succeeded();
    runs::finish(run_id, RunStatus::Unchanged, None).await.unwrap();

    runs::find(run_id).await.unwrap()
}

async fn roles() -> Vec<String> {
    db::query!(
        "SELECT concat_ws(' | ', deputy_id - 900000, role, body_type, body, first_day, coalesce(last_day::text, 'open'))
         FROM deputy_roles ORDER BY registry_import_id DESC, deputy_id, position"
    )
    .select_as()
    .await
    .unwrap()
}

#[laravel::test]
async fn only_the_roles_of_the_specification_are_stored(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    let id = FIRST_DEPUTY;
    let days = (START, None);
    for (title, group) in [
        ("Líder", PARTY),
        ("Líder", ("Bloco Parlamentar", "INV")), // the same name as the party
        ("Vice-Líder", ("Maioria no CN", "Maioria no CN")),
        ("1º Vice-Líder", ("Oposição na CD", "Oposição na CD")),
        ("Representante", PARTY),
        // None of these count.
        ("Presidente", PARTY),
        ("Presidente", ("Bloco Parlamentar", "INV")),
        ("Líder Administrativo", PARTY),
    ] {
        registry.1.leaders.push((57, leader(id, title, group, days)));
    }
    for title in ["1º Suplente de Secretário", "1º Secretário", "Presidente"] {
        registry.1.board.push((57, board(id + 1, title, days)));
    }
    for (title, committee) in [
        ("Presidente", COMMITTEE),
        ("3º Vice-Presidente", COMMITTEE),
        ("Titular", COMMITTEE),
        ("Relator", COMMITTEE),
        // A special committee or a subcommittee, with the permanent one's name.
        ("Presidente", COMMITTEE + 1),
    ] {
        registry.1.members.push((57, member(id + 2, title, committee, days)));
    }

    let run = collect(&app, &registry).await;

    assert_eq!(run.alerts, []);
    assert_eq!(
        roles().await,
        [
            "1 | first_vice_leader | opposition | Oposição na CD | 2023-02-01 | open",
            "1 | leader | bloc | INV | 2023-02-01 | open",
            "1 | leader | party | INV | 2023-02-01 | open",
            "1 | representative | party | INV | 2023-02-01 | open",
            "1 | vice_leader | majority | Maioria no CN | 2023-02-01 | open",
            "2 | first_substitute_secretary | board | Mesa Diretora | 2023-02-01 | open",
            "3 | chair | committee | Comissão Inventada | 2023-02-01 | open",
            "3 | third_vice_chair | committee | Comissão Inventada | 2023-02-01 | open",
        ]
    );

    Ok(())
}

#[laravel::test]
async fn repeated_and_touching_records_become_one_period(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    for days in [
        ("2023-03-10", Some("2023-03-15")),
        ("2023-03-01", Some("2023-03-09")),
        ("2023-03-01", Some("2023-03-09")),
        ("2023-04-01", None),
        ("2019-02-01", Some("2023-01-31")),
    ] {
        let leader = leader(FIRST_DEPUTY, "Líder", PARTY, days);
        registry.1.leaders.push((57, leader));
        let chair = member(FIRST_DEPUTY, "Presidente", COMMITTEE, days);
        registry.1.members.push((57, chair));
    }

    let first = collect(&app, &registry).await;
    let expected = [
        "1 | chair | committee | Comissão Inventada | 2023-03-01 | 2023-03-15",
        "1 | leader | party | INV | 2023-03-01 | 2023-03-15",
        "1 | chair | committee | Comissão Inventada | 2023-04-01 | open",
        "1 | leader | party | INV | 2023-04-01 | open",
    ];
    assert_eq!(roles().await, expected);

    // The order of the records doesn't matter, and a new role makes another registry.
    registry.1.leaders.reverse();
    registry.1.members.reverse();
    let again = collect(&app, &registry).await;
    assert_eq!(again.registry_import_id, first.registry_import_id);
    let role = board(FIRST_DEPUTY, "4º Suplente de Secretário", (START, None));
    registry.1.board.push((57, role));
    let changed = collect(&app, &registry).await;
    assert_ne!(changed.registry_import_id, first.registry_import_id);

    Ok(())
}

#[laravel::test]
async fn every_page_of_leaders_is_read(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    let ids = FIRST_DEPUTY..FIRST_DEPUTY + 250;
    registry.1.leaders = ids
        .map(|id| (57, leader(id, "Vice-Líder", PARTY, (START, None))))
        .collect();

    collect(&app, &registry).await;

    app.assert_database_count("deputy_roles", 250).await;

    Ok(())
}

#[laravel::test]
async fn what_needs_attention_never_blocks(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let _disk = storage::fake("local")?;
    let mut registry = Registry::default();
    registry.1.leaders = vec![
        (57, leader(FIRST_DEPUTY, "Título Inventado", PARTY, (START, None))),
        (57, leader(800_001, "Líder", PARTY, (START, None))),
    ];
    registry.1.board.clear();
    registry.1.members.clear();

    let run = collect(&app, &registry).await;

    let empty = |source: &str| Alert::EmptyRoles {
        source: source.into(),
        legislature: 57,
    };
    assert_eq!(
        run.alerts,
        [
            empty("board"),
            empty("committee members"),
            Alert::UnknownTitles {
                titles: vec!["Título Inventado (Partido Político)".into()]
            },
            Alert::RolesOfOthers {
                deputies: vec![800_001]
            },
        ]
    );
    app.assert_database_empty("deputy_roles").await;

    Ok(())
}

#[laravel::test]
async fn an_older_legislature_can_never_be_empty(app: Application) -> laravel::Result<()> {
    app.travel_to("2027-02-03T09:00:00Z".parse::<Timestamp>().unwrap());
    let run_id = runs::start(None).await?.unwrap();
    let mut registry = Registry::default();
    registry.1.board.retain(|(legislature, _)| *legislature == 58);
    {
        let _http = serve_with(&[], &registry);
        let result = app.job(CollectRoles { run_id }).await;
        result.assert_failed_with::<RegistryError>();
        assert_eq!(
            result.error().unwrap().to_string(),
            "the registry is incomplete: the board of legislature 57 are empty"
        );
    }

    let mut registry = Registry::default();
    registry.1.committees.clear();
    let _http = serve_with(&[], &registry);
    app.job(CollectRoles { run_id })
        .await
        .assert_failed_with::<RegistryError>();
    app.assert_database_empty("registry_parts").await;

    Ok(())
}

#[laravel::test]
async fn a_failed_answer_stops_the_collection(app: Application) -> laravel::Result<()> {
    in_june_2023(&app);
    let run_id = runs::start(None).await?.unwrap();

    for address in [
        "*/lideres?*",
        "*/legislaturas/57/mesa",
        "*/orgaos?*",
        "*/orgaosDeputados-L57.json",
    ] {
        for failure in [
            client::response().status(404),
            client::response().json(json!({ "erro": "invented" })),
        ] {
            let _http = Registry::default().serve(client::fake().with(address, failure));
            app.job(CollectRoles { run_id })
                .await
                .assert_failed_with::<RegistryError>();
        }
    }
    app.assert_database_empty("registry_parts").await;

    // The registry is never closed without them.
    let _http = serve_with(&[], &Registry::of(1));
    app.job(ListDeputies { run_id }).await.assert_succeeded();
    app.job(CollectHistories { run_id, part: 1 }).await.assert_succeeded();
    let result = app.job(CloseRegistry { run_id }).await;
    assert_eq!(
        result.error().unwrap().to_string(),
        "the registry is incomplete: the roles were not collected"
    );

    Ok(())
}

/// Uses a real queue, because only a worker repeats jobs and moves a chain forward.
#[tokio::test]
async fn a_repeated_job_never_duplicates_roles() {
    let app = sessions::committed_app_with("repeated_roles", &[("QUEUE_CONNECTION", "database")]).await;
    in_june_2023(&app);

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let mut registry = Registry::default();
        let ids = FIRST_DEPUTY..FIRST_DEPUTY + 150;
        registry.1.leaders = ids
            .map(|id| (57, leader(id, "Vice-Líder", PARTY, (START, None))))
            .collect();
        let expenses = |http: client::HttpFake| http.with(&chamber::url(2023), chamber::file(&chamber::rows(2023, 3)));
        {
            // The first page of leaders is read, and the second fails until the attempt ends...
            let _http = registry.serve(expenses(client::fake().with("*/lideres?itens=100&pagina=2", 503)));
            pipeline::start(None).await.unwrap();
            app.command("queue:work --stop-when-empty").await.assert_successful();
        }
        assert_eq!(runs::last().await.unwrap().unwrap().status, RunStatus::Running);
        app.assert_database_count("registry_parts", 5).await;
        app.assert_database_empty("deputy_roles").await;

        // ...and the job works in the second attempt.
        app.travel(laravel::time::ToSpan::minutes(2));
        let _http = registry.serve(expenses(client::fake()));
        app.command("queue:work --stop-when-empty").await.assert_successful();

        let run = runs::last().await.unwrap().unwrap();
        assert_eq!(run.status, RunStatus::Published, "{:?}", run.reason);
        app.assert_database_count("deputy_roles", 150).await;

        // The next run finds the same registry.
        app.travel(laravel::time::ToSpan::minutes(2));
        pipeline::start(None).await.unwrap();
        app.command("queue:work --stop-when-empty").await.assert_successful();
        assert_eq!(runs::last().await.unwrap().unwrap().status, RunStatus::Unchanged);
        app.assert_database_count("deputy_roles", 150).await;
    })
    .await;
}
