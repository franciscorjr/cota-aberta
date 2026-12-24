#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::site::filters::{RankingFilters, RankingQuery};
use app::services::site::people::{self, Person};
use app::services::site::ranking::{Ranking, build};
use app::services::site::version;
use cota_core::period::{Date, last_settled_month};
use cota_core::quota::MONTH_UNITS;
use cota_core::timeline::{Period, Timeline};
use laravel::storage;
use laravel::testing::prelude::*;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

fn today() -> Timeline {
    let today = Date::new(2026, 12, 24);

    Timeline::new(57, today, Some(last_settled_month(today)))
}

/// Reads a query string such as `uf=SP&pagina=2`.
fn read(query: &str) -> RankingFilters {
    let mut values = RankingQuery::default();
    for (name, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
        let value = Some(value.to_owned());
        match name {
            "periodo" => values.periodo = value,
            "ordem" => values.ordem = value,
            "sentido" => values.sentido = value,
            "uf" => values.uf = value,
            "partido" => values.partido = value,
            "despesa" => values.despesa = value,
            "pagina" => values.pagina = value,
            _ => {}
        }
    }

    RankingFilters::read(values, &today())
}

/// A whole year in office with a base quota of R$ 1,000.00.
fn person(id: i32, name: &str, state: &str, party: &str, category_cents: [i64; 7]) -> Person {
    Person {
        id,
        name: name.into(),
        state: state.into(),
        party: party.into(),
        default_period: "2025".into(),
        exercise_days: 365,
        month_units: 12 * MONTH_UNITS,
        base_quota_cents: 100_000,
        used_cents: category_cents.iter().sum(),
        category_cents,
    }
}

fn four() -> Vec<Person> {
    vec![
        person(1, "Zélia", "SP", "AAA", [50_000, 0, 0, 0, 0, 0, 0]),
        person(2, "Ágata", "SP", "BBB", [0, 40_000, 10_000, 0, 0, 0, 0]),
        person(3, "Bia", "RJ", "AAA", [0, 90_000, 0, 0, 0, 0, 0]),
        person(4, "Caio", "RJ", "BBB", [10_000, 0, 0, 0, 0, 0, 0]),
    ]
}

fn lines(ranking: &Ranking) -> Vec<(usize, &str, i64)> {
    ranking
        .lines
        .iter()
        .map(|line| (line.position, line.name.as_str(), line.share))
        .collect()
}

#[test]
fn each_choice_has_a_single_url() {
    for (query, url) in [
        ("", "/ranking"),
        ("periodo=2025&ordem=percentual&sentido=maior&pagina=1", "/ranking"),
        ("sentido=menor&periodo=57", "/ranking?periodo=57&sentido=menor"),
        (
            "pagina=3&despesa=combustiveis&partido=UNIÃO&uf=SP&sentido=menor&ordem=media&periodo=2026",
            "/ranking?periodo=2026&ordem=media&sentido=menor&uf=SP&partido=UNI%C3%83O&despesa=combustiveis&pagina=3",
        ),
        ("ordem=total&partido=S.PART.", "/ranking?ordem=total&partido=S.PART."),
    ] {
        assert_eq!(read(query).url(&today()), url, "{query}");
    }
}

#[test]
fn invalid_values_leave_the_defaults() {
    for query in [
        "periodo=1999",
        "periodo=2027",
        "periodo=58",
        "periodo=02025",
        "ordem=nome",
        "sentido=lado",
        "uf=sp",
        "uf=XX",
        "despesa=missao-oficial",
        "despesa=air_travel",
        "pagina=0",
        "pagina=-1",
        "pagina=+2",
        "pagina=99999999999999999999999",
        "outro=1",
    ] {
        assert_eq!(read(query), RankingFilters::new(Period::Year(2025)), "{query}");
    }
}

#[test]
fn a_party_or_a_page_that_does_not_exist_is_dropped() {
    let people = four();

    let ranking = build(&people, read("partido=CCC"));
    assert_eq!((ranking.filters.party, ranking.shown), (None, 4));
    let ranking = build(&people, read("partido=BBB&pagina=2"));
    assert_eq!((ranking.filters.page, ranking.lines.len()), (1, 2));
}

#[test]
fn the_state_and_the_party_keep_the_position() {
    let people = four();

    let ranking = build(&people, read(""));
    assert_eq!(
        lines(&ranking),
        [(1, "Bia", 900), (2, "Ágata", 500), (2, "Zélia", 500), (4, "Caio", 100)]
    );
    assert_eq!(ranking.parties, ["AAA", "BBB"]);

    let ranking = build(&people, read("uf=RJ"));
    assert_eq!(lines(&ranking), [(1, "Bia", 900), (4, "Caio", 100)]);
    assert_eq!((ranking.shown, ranking.compared), (2, 4));
    assert_eq!(lines(&build(&people, read("partido=BBB&uf=SP"))), [(2, "Ágata", 500)]);
    assert_eq!(
        lines(&build(&people, read("sentido=menor&uf=RJ"))),
        [(1, "Caio", 100), (4, "Bia", 900)]
    );
}

#[test]
fn the_kind_of_expense_changes_the_position() {
    let people = four();

    // Flights include the ones of official missions, over the whole base quota.
    let ranking = build(&people, read("despesa=passagens"));
    assert_eq!(
        lines(&ranking),
        [(1, "Bia", 900), (2, "Ágata", 500), (3, "Caio", 0), (3, "Zélia", 0)]
    );
    let ranking = build(&people, read("despesa=divulgacao&uf=RJ"));
    assert_eq!(lines(&ranking), [(2, "Caio", 100), (3, "Bia", 0)]);
    assert_eq!(ranking.lines[0].used_cents, 10_000);
    assert_eq!(ranking.lines[0].average_cents, 833);
}

#[test]
fn each_page_has_fifty_deputies() {
    let people: Vec<_> = (0..120)
        .map(|id| person(id, &format!("Pessoa {id:03}"), "SP", "AAA", [0; 7]))
        .collect();

    let ranking = build(&people, read("pagina=3"));

    assert_eq!((ranking.pages, ranking.lines.len()), (3, 20));
    // Everyone is tied, so the order is the one of the names.
    assert_eq!(ranking.lines[0].name, "Pessoa 100");
    assert_eq!(ranking.lines[0].position, 1);
}

#[test]
fn links_name_the_period_unless_the_profile_opens_in_it() {
    let mut people = four();
    people[2].default_period = "2026".into();

    let ranking = build(&people, read(""));
    assert_eq!(ranking.lines[0].url, "/deputados/3-bia?periodo=2025");
    assert_eq!(ranking.lines[1].url, "/deputados/2-agata");
    let ranking = build(&people, read("periodo=2026"));
    assert_eq!(ranking.lines[0].url, "/deputados/3-bia");
    assert_eq!(ranking.lines[1].url, "/deputados/2-agata?periodo=2026");
}

#[laravel::test]
async fn the_version_gives_each_deputy_a_party_and_a_state(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let registry = registry(&[
        // Changed parties in 2023, and again in a month that isn't settled.
        (
            ANA,
            deputy(
                ANA,
                "Ana Inventada",
                "RJ",
                &[
                    (FEBRUARY, "Exercício", "AAA"),
                    ("2023-10-05T10:00", "Exercício", "BBB"),
                    ("2024-10-05T10:00", "Exercício", "CCC"),
                ],
            ),
        ),
        // Left in June 2023, and changed parties later.
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Inventado",
                "GO",
                &[
                    (FEBRUARY, "Exercício", "AAA"),
                    ("2023-06-10T10:00", "Licença", "AAA"),
                    ("2023-08-10T10:00", "Licença", "BBB"),
                ],
            ),
        ),
        // Entered in 2024.
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Inventada",
                "AC",
                &[("2024-02-01T10:00", "Exercício", "DDD")],
            ),
        ),
    ]);
    publish(
        &app,
        &registry,
        &[
            expense(ANA, "2023-05", "100.00", &[]),
            expense(ANA, "2023-05", "50.00", &[("numSubCota", "996")]),
            expense(ANA, "2024-10", "7.00", &[]),
        ],
    )
    .await;

    let version = version::current().await?.unwrap();
    assert_eq!(version.verified_on.to_string(), "2024-12-24");
    assert_eq!(version.timeline().default_period(), Period::Year(2023));
    let find = async |period| -> laravel::Result<_> {
        let people = people::in_office(&version, period).await?;

        Ok([ANA, BRUNO, CARLA].map(|id| people.iter().find(|person| person.id == id).cloned()))
    };

    let [ana, bruno, carla] = find(Period::Year(2023)).await?;
    let ana = ana.unwrap();
    assert_eq!((ana.party.as_str(), ana.state.as_str()), ("BBB", "RJ"));
    assert_eq!(
        (ana.used_cents, ana.category_cents),
        (15_000, [0, 0, 5000, 0, 0, 10_000, 0])
    );
    let bruno = bruno.unwrap();
    assert_eq!(
        (bruno.party.as_str(), bruno.exercise_days),
        ("AAA", 28 + 31 + 30 + 31 + 10)
    );
    assert_eq!(carla, None);

    let [ana, bruno, carla] = find(Period::Year(2024)).await?;
    assert_eq!(ana.unwrap().party, "BBB");
    assert_eq!(bruno, None);
    let carla = carla.unwrap();
    assert_eq!(
        (carla.name.as_str(), carla.default_period.as_str()),
        ("Carla Inventada", "2024")
    );

    Ok(())
}

#[laravel::test]
async fn a_version_without_a_registry_counts_as_none(_app: Application) -> laravel::Result<()> {
    assert_eq!(version::current().await?, None);

    Ok(())
}
