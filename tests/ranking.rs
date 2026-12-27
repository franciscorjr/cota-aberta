#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::site::filters::{RankingFilters, RankingQuery};
use app::services::site::people::{self, Person};
use app::services::site::ranking::{self, Ranking};
use app::services::site::version;
use cota_core::period::{Date, last_settled_month};
use cota_core::quota::MONTH_UNITS;
use cota_core::timeline::{Period, Span, Timeline};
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
            "de" => values.de = value,
            "ate" => values.ate = value,
            "ordem" => values.ordem = value,
            "sentido" => values.sentido = value,
            "uf" => values.uf = value,
            "partido" => values.partido = value,
            "despesa" => values.despesa = value,
            "nome" => values.nome = value,
            "pagina" => values.pagina = value,
            _ => {}
        }
    }

    RankingFilters::read(values, &today())
}

fn build(people: &[Person], filters: RankingFilters) -> Ranking {
    let min_days = today().min_exercise_days(filters.span);

    ranking::build(people, filters, min_days)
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
        .map(|line| (line.position, line.name.as_str(), line.share.unwrap()))
        .collect()
}

#[test]
fn each_choice_has_a_single_url() {
    for (query, url) in [
        ("", "/ranking"),
        ("periodo=2025&ordem=percentual&sentido=maior&pagina=1", "/ranking"),
        ("sentido=menor&periodo=57", "/ranking?periodo=57&sentido=menor"),
        (
            "pagina=3&nome= Ana  Inventada &despesa=combustiveis&partido=UNIÃO&uf=SP&sentido=menor&ordem=media&periodo=2026",
            "/ranking?periodo=2026&ordem=media&sentido=menor&uf=SP&partido=UNI%C3%83O&despesa=combustiveis&nome=Ana%20Inventada&pagina=3",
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
        "nome=A",
        "nome=  A  ",
        "nome=<>",
        "nome=@@",
        "nome=---",
        "nome=🙂🙂",
    ] {
        assert_eq!(read(query), RankingFilters::new(Period::Year(2025)), "{query}");
    }
}

#[test]
fn a_range_has_a_single_url() {
    for (query, url) in [
        ("de=2025-03&ate=2025-07", "/ranking?de=2025-03&ate=2025-07"),
        ("de=2025-03&ate=2025-07&periodo=2024", "/ranking?de=2025-03&ate=2025-07"),
        (
            "ate=2025-04&de=2025-04&despesa=combustiveis",
            "/ranking?de=2025-04&ate=2025-04&despesa=combustiveis",
        ),
        (
            "de=2024-11&ate=2025-02&ordem=media",
            "/ranking?de=2024-11&ate=2025-02&ordem=media",
        ),
        ("de=2025-03&ate=2025-07&ordem=total", "/ranking?de=2025-03&ate=2025-07"),
        // There is no share in a range.
        (
            "de=2025-03&ate=2025-07&ordem=percentual",
            "/ranking?de=2025-03&ate=2025-07",
        ),
        // The address keeps the month that was asked for, even if it isn't settled.
        ("de=2026-06&ate=2026-10", "/ranking?de=2026-06&ate=2026-10"),
        // Only a closed period takes the place of its months.
        ("de=2024-01&ate=2024-12", "/ranking?periodo=2024&ordem=total"),
        (
            "de=2024-01&ate=2024-12&ordem=media",
            "/ranking?periodo=2024&ordem=media",
        ),
        ("de=2025-01&ate=2025-12&ordem=percentual", "/ranking?ordem=total"),
        ("de=2026-01&ate=2026-08", "/ranking?de=2026-01&ate=2026-08"),
        // Invalid months are as if they weren't there.
        ("de=2025-07&ate=2025-03&periodo=2024", "/ranking?periodo=2024"),
        ("de=2025-03", "/ranking"),
        ("ate=2025-03&ordem=percentual", "/ranking"),
        ("de=2025-3&ate=2025-07", "/ranking"),
        ("de=2025-00&ate=2025-07", "/ranking"),
        ("de=2025-03&ate=2025-13", "/ranking"),
        ("de=2022-12&ate=2023-03", "/ranking"),
        ("de=2026-06&ate=2027-01", "/ranking"),
    ] {
        assert_eq!(read(query).url(&today()), url, "{query}");
    }
}

#[test]
fn the_measure_follows_the_months() {
    let changed = |query: &str, span: Span| {
        let mut filters = read(query);
        filters.set_span(span);

        filters.url(&today())
    };
    let range = Span::Months((2025, 3), (2025, 7));
    let year = Span::Period(Period::Year(2024));

    assert_eq!(changed("de=2025-03&ate=2025-07", year), "/ranking?periodo=2024");
    assert_eq!(
        changed("de=2025-03&ate=2025-07&ordem=media", year),
        "/ranking?periodo=2024&ordem=media"
    );
    assert_eq!(changed("", range), "/ranking?de=2025-03&ate=2025-07");
    assert_eq!(
        changed("ordem=media", range),
        "/ranking?de=2025-03&ate=2025-07&ordem=media"
    );
}

#[test]
fn a_range_shows_no_share_and_opens_the_expenses_that_make_the_number() {
    let people = four();
    let ranking = build(&people, read("de=2025-03&ate=2025-07&despesa=passagens"));

    assert!(ranking.lines.iter().all(|line| line.share.is_none()));
    assert_eq!(
        ranking.lines[0].url,
        "/deputados/3-bia/despesas?de=2025-03&ate=2025-07&despesa=passagens-e-missao"
    );
    let ranking = build(&people, read("de=2025-03&ate=2025-07&despesa=divulgacao"));
    assert_eq!(
        ranking.lines[0].url,
        "/deputados/1-zelia/despesas?de=2025-03&ate=2025-07&despesa=divulgacao"
    );
}

#[test]
fn who_is_out_but_used_more_than_the_first_place_is_named() {
    let mut people = four();
    (people[2].exercise_days, people[3].exercise_days) = (20, 30);
    let above = |query: &str| -> Vec<(String, i64, i64)> {
        build(&people, read(query))
            .above
            .into_iter()
            .map(|person| (person.name, person.days, person.used_cents))
            .collect()
    };

    let bia = vec![("Bia".to_owned(), 20, 90_000)];
    assert_eq!(above("de=2025-04&ate=2025-04"), bia);
    // Not only when their state is on the screen.
    assert_eq!(above("de=2025-04&ate=2025-04&uf=SP"), bia);
    // Bia used nothing with it, and the other orders don't start with the largest total.
    assert!(above("de=2025-04&ate=2025-04&despesa=divulgacao").is_empty());
    assert!(above("de=2025-04&ate=2025-04&ordem=media").is_empty());
    assert!(above("de=2025-04&ate=2025-04&sentido=menor").is_empty());
    // In 30 days, who was in office in all of them is compared.
    let april = build(&people, read("de=2025-04&ate=2025-04"));
    assert_eq!(april.compared, 3);
    assert_eq!(build(&people, read("de=2025-03&ate=2025-07")).compared, 2);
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

/// The names that this search finds, in the order of the ranking.
fn found(people: &[Person], query: &str) -> Vec<String> {
    build(people, read(query))
        .lines
        .into_iter()
        .map(|line| line.name)
        .collect()
}

#[test]
fn names_are_compared_without_accents_capitals_or_punctuation() {
    let people: Vec<_> = ["Ágata D'Ávila", "José Inventado-Silva", "Zé Inventado"]
        .into_iter()
        .zip(1..)
        .map(|(name, id)| person(id, name, "SP", "AAA", [0; 7]))
        .collect();

    for (name, expected) in [
        ("agata", vec!["Ágata D'Ávila"]),
        ("ÁGATA", vec!["Ágata D'Ávila"]),
        ("A\u{301}gata", vec!["Ágata D'Ávila"]),
        ("d'avila", vec!["Ágata D'Ávila"]),
        ("D’Ávila", vec!["Ágata D'Ávila"]),
        ("davila", vec!["Ágata D'Ávila"]),
        ("avila agata", vec!["Ágata D'Ávila"]),
        ("inventado silva", vec!["José Inventado-Silva"]),
        ("silva, jose", vec!["José Inventado-Silva"]),
        ("inventado-silva", vec!["José Inventado-Silva"]),
        ("inven", vec!["José Inventado-Silva", "Zé Inventado"]),
        ("jose agata", vec![]),
        ("<script>alert(1)</script>", vec![]),
        ("%'; --a", vec!["Ágata D'Ávila", "José Inventado-Silva", "Zé Inventado"]),
    ] {
        assert_eq!(found(&people, &format!("nome={name}")), expected, "{name}");
    }
}

#[test]
fn a_name_has_from_two_to_sixty_characters() {
    for (length, is_kept) in [(1, false), (2, true), (60, true), (61, false)] {
        let name = "ã".repeat(length);

        assert_eq!(read(&format!("nome={name}")).name, is_kept.then_some(name), "{length}");
    }
}

#[test]
fn the_name_keeps_the_position() {
    let people = four();

    let ranking = build(&people, read("nome=caio"));
    assert_eq!(lines(&ranking), [(4, "Caio", 100)]);
    assert_eq!((ranking.shown, ranking.compared), (1, 4));
    // With each of the other filters...
    assert_eq!(lines(&build(&people, read("nome=ia&uf=RJ"))), [(1, "Bia", 900)]);
    assert_eq!(lines(&build(&people, read("nome=ia&uf=SP"))), [(2, "Zélia", 500)]);
    assert_eq!(lines(&build(&people, read("nome=ia&partido=BBB"))), []);
    assert_eq!(
        lines(&build(&people, read("nome=caio&despesa=divulgacao"))),
        [(2, "Caio", 100)]
    );
    assert_eq!(
        lines(&build(&people, read("nome=caio&sentido=menor"))),
        [(1, "Caio", 100)]
    );
}

#[test]
fn the_pages_of_a_name_are_its_own() {
    let people: Vec<_> = (0..120)
        .map(|id| {
            person(
                id,
                &format!("{} {id:03}", if id < 60 { "Ana" } else { "Bia" }),
                "SP",
                "AAA",
                [0; 7],
            )
        })
        .collect();

    let ranking = build(&people, read("nome=bia&pagina=2"));
    assert_eq!((ranking.pages, ranking.shown, ranking.lines.len()), (2, 60, 10));
    assert_eq!(ranking.lines[0].name, "Bia 110");
    assert_eq!(build(&people, read("nome=bia&pagina=3")).filters.page, 1);
}

#[test]
fn a_name_also_finds_who_has_no_position() {
    let mut people = four();
    people.extend((10..17).map(|id| Person {
        exercise_days: if id == 10 { 90 } else { 89 },
        ..person(
            id,
            &format!("Bia {id}"),
            if id == 11 { "SP" } else { "RJ" },
            "AAA",
            [0; 7],
        )
    }));

    let ranking = build(&people, read("nome=bia&periodo=2026"));
    assert_eq!(ranking.lines.len(), 2);
    let names: Vec<_> = ranking.unranked.iter().map(|person| person.name.as_str()).collect();
    assert_eq!(names, ["Bia 11", "Bia 12", "Bia 13", "Bia 14", "Bia 15"]);
    assert_eq!(ranking.unranked[0].days, 89);
    assert_eq!(ranking.unranked[0].url, "/deputados/11-bia-11?periodo=2026");

    assert_eq!(build(&people, read("nome=bia&uf=SP")).unranked.len(), 1);
    assert!(build(&people, read("nome=bia&partido=BBB")).unranked.is_empty());
    assert!(build(&people, read("uf=SP")).unranked.is_empty());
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

/// Ana is in office in the whole legislature, and Bruno only until 20/6/2023.
async fn publish_two(app: &Application) {
    let registry = registry(&[
        (
            ANA,
            deputy(ANA, "Ana Inventada", "SP", &[(FEBRUARY, "Exercício", "AAA")]),
        ),
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Inventado",
                "RJ",
                &[(FEBRUARY, "Exercício", "AAA"), ("2023-06-20T12:00", "Licença", "AAA")],
            ),
        ),
    ]);
    publish(
        app,
        &registry,
        &[
            expense(ANA, "2023-05", "100.00", &[]),
            expense(ANA, "2023-06", "50.00", &[("numSubCota", "998")]),
            expense(ANA, "2023-06", "25.00", &[("numSubCota", "3")]),
            expense(BRUNO, "2023-06", "900.00", &[]),
            expense(ANA, "2024-08", "7.00", &[]),
            expense(ANA, "2024-09", "1.00", &[]),
        ],
    )
    .await;
}

#[laravel::test]
async fn a_range_adds_up_only_its_months(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    app.get("/ranking?de=2023-06&ate=2023-06")
        .await
        .assert_ok()
        .assert_inertia()
        .url("/ranking?de=2023-06&ate=2023-06")
        .equals("period.label", "junho de 2023")
        .equals("period.isRange", true)
        .equals("period.cut", json!(null))
        .equals("measure", "total")
        .has_count("measures", 2)
        .has_count("rangeNotes", 2)
        .equals("minExerciseDays", 30)
        .equals("deputies.0.usedCents", 7500)
        .equals("deputies.0.share", json!(null))
        .equals("above.0.name", "Bruno Inventado")
        .equals("above.0.days", 20)
        .equals("above.0.usedCents", 90_000)
        // Everyone is in the total, compared or not.
        .equals("totalCents", 97_500)
        .equals("months.first", "2023-06")
        .equals("months.last", "2023-06")
        // From February of 2023 to August of 2024.
        .has_count("months.options", 19);
    app.get("/ranking?de=2023-05&ate=2023-06&despesa=passagens")
        .await
        .assert_inertia()
        .equals("deputies.0.usedCents", 5000)
        .equals("totalCents", 5000)
        .equals("minExerciseDays", 61)
        .has_count("rangeNotes", 1);

    Ok(())
}

#[laravel::test]
async fn a_range_stops_in_the_last_settled_month(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    app.get("/ranking?de=2024-07&ate=2024-10")
        .await
        .assert_inertia()
        .url("/ranking?de=2024-07&ate=2024-10")
        .equals("period.label", "julho a agosto de 2024")
        .equals(
            "period.cut",
            "Os dados completos vão até agosto de 2024, e a conta para nesse mês. O pedido ia até outubro de 2024.",
        )
        .equals("deputies.0.usedCents", 700)
        .equals("totalCents", 700);
    app.get("/ranking?de=2024-09&ate=2024-10")
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "period.cut",
            "Ainda não há dados completos para esses meses. O último mês consolidado é agosto de 2024.",
        )
        .has_count("deputies", 0)
        .equals("totalCents", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_total_never_looks_like_the_one_of_a_group(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    for (query, total) in [
        ("periodo=2023", json!(107_500)),
        ("periodo=2023&despesa=combustiveis", json!(102_500)),
        ("periodo=2023&uf=SP", json!(null)),
        ("periodo=2023&partido=AAA", json!(null)),
        ("periodo=2023&nome=ana", json!(null)),
        ("de=2023-05&ate=2023-06&uf=SP", json!(null)),
    ] {
        app.get(format!("/ranking?{query}"))
            .await
            .assert_inertia()
            .equals("totalCents", total);
    }

    Ok(())
}

#[laravel::test]
async fn whoever_was_in_office_for_a_part_of_the_period_has_the_days(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    // Until August of 2024, the mandate has 578 days.
    for (query, period_days) in [
        ("periodo=2023", 334),
        ("periodo=57", 578),
        ("de=2023-02&ate=2023-06", 150),
    ] {
        for (name, days) in [("ana", period_days), ("bruno", 140)] {
            app.get(format!("/ranking?{query}&nome={name}"))
                .await
                .assert_inertia()
                .equals("periodDays", period_days)
                .has_count("deputies", 1)
                .equals("deputies.0.exerciseDays", days);
        }
    }

    Ok(())
}

#[laravel::test]
async fn the_button_of_the_filters_counts_the_order(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    for (query, count) in [
        ("periodo=2023", 0),
        ("ordem=total", 1),
        ("ordem=media&uf=SP", 2),
        // The total is the default one in a range.
        ("de=2023-05&ate=2023-06&ordem=total", 0),
    ] {
        app.get(format!("/ranking?{query}"))
            .await
            .assert_inertia()
            .equals("filterCount", count);
    }

    Ok(())
}

#[laravel::test]
async fn who_has_no_party_is_named_in_the_filter(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let registry = registry(&[(
        ANA,
        deputy(ANA, "Ana Inventada", "SP", &[(FEBRUARY, "Exercício", "S.PART.")]),
    )]);
    publish(&app, &registry, &[expense(ANA, "2023-05", "20.00", &[])]).await;

    app.get("/ranking?partido=S.PART.")
        .await
        .assert_inertia()
        .url("/ranking?partido=S.PART.")
        .equals("deputies.0.party", "S.PART.")
        .satisfies("parties", |parties: Vec<serde_json::Value>| {
            parties
                .iter()
                .any(|party| party["label"] == "Sem partido" && party["url"] == "/ranking?partido=S.PART.")
        });

    Ok(())
}
