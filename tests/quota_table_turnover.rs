//! What the site shows while the base quota of 2027 isn't known, and once it is, with invented data.

#[path = "support/ask.rs"]
mod ask;
#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use std::cell::RefCell;

use app::services::ask::reply::{Kind, Reply};
use app::services::ingestion::runs::{self, Alert, Run, RunStatus};
use app::services::ingestion::{pipeline, snapshots};
use app::services::questions::Problem;
use app::services::questions::rankings::{AddEveryone, rank, total};
use app::services::site::version;
use ask::{answer, plain};
use chamber::{Deputy, FIRST_DEPUTY, Registry, Row, event_with, file, listed, url};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{context, db, storage};
use serde_json::Value;
use site::{ANA, FEBRUARY, deputy, expense, registry};

/// Elected for the 58th legislature only.
const NOVA: i32 = FIRST_DEPUTY + 700;
/// Paid only in February 2027.
const NEW_COMPANY: &str = "22333444000181";
const WITHHELD: &str = "Os dados a partir de fevereiro de 2027 aparecem depois que incluirmos os novos valores da cota, definidos pela Câmara.";
const SP_2023: i64 = 4_283_733;
const SP_2026: i64 = 4_872_746;
/// Invented: the real amounts aren't known.
const SP_2027: i64 = 5_000_000;

/// Everyone leaves on the last day of the 57th. From February on, all but one are in the 58th too, and
/// there is someone new.
fn chamber(is_new_legislature: bool) -> Registry {
    let mut registry = registry(&[(ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")]))]);
    if !is_new_legislature {
        return registry;
    }

    let enters = |id: i32, name: &str| {
        let changes = [
            ("idLegislatura", json!(58)),
            ("nome", json!(name)),
            ("nomeEleitoral", json!(name)),
        ];

        (
            listed(id, &changes),
            event_with("2027-02-01T12:00", "Exercício", &changes),
        )
    };
    for (id, person) in &mut registry.0 {
        person.events.push(event_with("2027-01-31T23:59", "FIM_MANDATO", &[]));
        if *id != FIRST_DEPUTY + 512 {
            let name = if *id == ANA {
                "Ana Quimera"
            } else {
                "Deputada Inventada"
            };
            let (listed, event) = enters(*id, name);
            person.listed.push(listed);
            person.events.push(event);
        }
    }
    let (listed, event) = enters(NOVA, "Nova Fictícia");
    registry.0.insert(
        NOVA,
        Deputy {
            listed: vec![listed],
            events: vec![event],
        },
    );

    registry
}

fn expenses(year: i32, has_february: bool) -> Vec<Row> {
    if year < 2027 {
        return vec![
            expense(ANA, &format!("{year}-05"), "100.00", &[]),
            expense(ANA, &format!("{year}-12"), "10.00", &[]),
        ];
    }

    let mut rows = vec![expense(ANA, "2027-01", "1.00", &[])];
    if has_february {
        let company = [("txtCNPJCPF", NEW_COMPANY), ("txtFornecedor", "GRÁFICA NOVA")];
        rows.push(expense(ANA, "2027-02", "2222.00", &company));
        rows.push(expense(NOVA, "2027-02", "3333.00", &company));
    }

    rows
}

/// The daily run of a day, at 6:00 in Brasília.
async fn ingest(app: &Application, day: &str, has_file: bool) -> Run {
    app.travel_to(format!("{day}T09:00:00Z").parse::<Timestamp>().unwrap());
    let is_new_legislature = day >= "2027-02";
    let http = (2023..=2027).fold(client::fake(), |http, year| {
        if year == 2027 && !has_file {
            http.with(&url(year), 404)
        } else {
            http.with(&url(year), file(&expenses(year, is_new_legislature)))
        }
    });
    let _http = chamber(is_new_legislature).serve(http);
    let _ = pipeline::start(None).await;

    runs::last().await.unwrap().unwrap()
}

/// What a migration with the new table will do, once the Chamber publishes it.
async fn add_table_of_2027() -> laravel::Result<()> {
    db::query!(
        "INSERT INTO base_quotas (state, monthly_cents, valid_from)
         SELECT state, {SP_2027}, '2027-02-01' FROM base_quotas WHERE valid_from = '2026-03-01'"
    )
    .insert()
    .await?;

    Ok(())
}

/// Some of the props of a page.
async fn page(app: &Application, url: &str, names: &[&str]) -> Value {
    let response = app.get(url).await;
    response.assert_ok();
    let props = RefCell::new(json!({}));
    for name in names {
        response.assert_inertia().satisfies(name, |value: Value| {
            props.borrow_mut()[*name] = value;
            true
        });
    }

    props.into_inner()
}

/// The first line of a reply, or the text that explains why there is none.
fn said(reply: &Reply) -> String {
    let text = reply.headline.as_ref().or(reply.texts.first()).cloned();

    format!(
        "{}{}",
        if reply.kind == Kind::Answer { "" } else { "! " },
        plain(&text.unwrap_or_default())
    )
}

/// What a visitor sees on a day: the default period and the last month, the home page, the ranking and
/// the chat.
async fn seen(app: &Application) -> String {
    // The version is the same during a whole request, and here nothing else starts another one...
    context::forget_hidden("snapshot:current");
    let version = version::current().await.unwrap().unwrap();
    let timeline = version.timeline();
    let month = |(year, month): (i32, u8)| format!("{year}-{month:02}");
    let code = |value: &Value| month((value[0].as_i64().unwrap() as i32, value[1].as_i64().unwrap() as u8));
    let home = page(app, "/", &["overview", "quota"]).await;
    let quota = &home["quota"];
    let label = |props: &Value| props["period"]["label"].as_str().unwrap().to_owned();
    let mut labels = Vec::new();
    for url in ["/ranking", "/ranking?periodo=2027", "/ranking?periodo=58"] {
        let ranking = page(app, url, &["period", "compared"]).await;
        labels.push(format!("{} {}", label(&ranking), ranking["compared"]));
    }
    let chat = async |fields| said(&answer("ranking", fields).await);

    [
        format!(
            "default {}, until {}",
            timeline.default_period(),
            month(timeline.current)
        ),
        format!(
            "home {} {}, quota {} {}",
            code(&home["overview"]["last"]),
            home["overview"]["usedCents"],
            quota["highestCents"],
            if quota["until"].is_null() {
                "now".into()
            } else {
                code(&quota["until"])
            },
        ),
        format!("ranking {}", labels.join(", ")),
        format!("chat {}", chat(json!({"medida": "total"})).await),
        format!(
            "chat 2027 {}",
            chat(json!({"periodo": "2027", "medida": "total"})).await
        ),
    ]
    .join("\n")
}

/// Goes through the days with the file of 2027 already published.
async fn walk(app: &Application, days: &[(&str, RunStatus, &str)], has_table: bool) -> laravel::Result<()> {
    for (day, status, expected) in days {
        if has_table && *day == "2027-02-01" {
            add_table_of_2027().await?;
        }
        let run = ingest(app, day, true).await;

        assert_eq!(run.status, *status, "{day}: {:?}", run.reason);
        let missing = Alert::MissingBaseQuota { year: 2027, month: 2 };
        let is_missing = *day >= "2027-02" && !has_table;
        assert_eq!(run.alerts, Vec::from_iter(is_missing.then_some(missing)), "{day}");
        let expected: Vec<_> = expected.lines().map(str::trim).collect();
        assert_eq!(seen(app).await, expected.join("\n"), "{day}");
        // Whatever the table, no amount of 2027 is compared with the one of 2026.
        assert_eq!(
            quotas_from_february().await,
            Vec::from_iter((*day >= "2027-02" && has_table).then_some(SP_2027))
        );
        app.get("/metodologia")
            .await
            .assert_inertia()
            .equals("withheld", if is_missing { json!(WITHHELD) } else { json!(null) });
    }

    Ok(())
}

/// The base quotas of a whole month from February 2027 on.
async fn quotas_from_february() -> Vec<i64> {
    db::query!(
        "SELECT DISTINCT base_quota_cents FROM deputy_months
         WHERE snapshot_id = (SELECT snapshot_id FROM current_snapshot) AND (year, month) >= (2027, 2)"
    )
    .select_as()
    .await
    .unwrap()
}

const JANUARY: [(&str, RunStatus, &str); 2] = [
    (
        "2027-01-01",
        RunStatus::Published,
        "default 2025, until 2027-01
         home 2026-09 43000, quota 5847470 now
         ranking 2025 513, 2025 513, 2025 513
         chat Ana Quimera foi quem mais usou a cota em 2025: R$ 110,00.
         chat 2027 ! O site só tem dados a partir de fevereiro de 2023. Você pode perguntar sobre 2023, 2024, 2025 ou 2026.",
    ),
    (
        "2027-01-31",
        RunStatus::Published,
        "default 2025, until 2027-01
         home 2026-10 43000, quota 5847470 now
         ranking 2025 513, 2025 513, 2025 513
         chat Ana Quimera foi quem mais usou a cota em 2025: R$ 110,00.
         chat 2027 ! O site só tem dados a partir de fevereiro de 2023. Você pode perguntar sobre 2023, 2024, 2025 ou 2026.",
    ),
];

#[laravel::test]
async fn without_the_new_table_the_site_stops_in_january(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    walk(&app, &JANUARY, false).await?;
    let days = [
        ("2027-02-01", RunStatus::Published, 2025, "2026-10 43000"),
        ("2027-02-28", RunStatus::Published, 2025, "2026-11 43000"),
        ("2027-03-01", RunStatus::Unchanged, 2025, "2026-11 43000"),
        // 2026 is closed now, and January 2027 on the last day.
        ("2027-03-31", RunStatus::Published, 2026, "2026-12 44000"),
        ("2027-05-29", RunStatus::Published, 2026, "2027-01 44100"),
    ];
    for (day, status, year, home) in days {
        let expected = format!(
            "default {year}, until 2027-01
             home {home}, quota 5847470 2027-01
             ranking {year} 513, {year} 513, {year} 513
             chat Ana Quimera foi quem mais usou a cota em {year}: R$ 110,00.
             chat 2027 ! {WITHHELD}"
        );
        walk(&app, &[(day, status, &expected)], false).await?;
    }

    // January is still updated, and nothing of the next months is anywhere.
    app.get("/deputados/900001-ana-quimera?periodo=57")
        .await
        .assert_inertia()
        .equals("usage.usedCents", 44_100)
        .equals("usage.baseQuotaCents", 37 * SP_2023 + 11 * SP_2026);
    app.get("/comparar?ids=900001,900002&periodo=2027")
        .await
        .assert_inertia()
        .equals("period.label", "2026")
        .equals("deputies.0.usage.usedCents", 11_000);
    for url in [
        "/deputados/900001-ana-quimera?periodo=2027",
        "/deputados/900001-ana-quimera/despesas?periodo=57",
        "/deputados/900001-ana-quimera/despesas?de=2027-01&ate=2027-02",
        "/deputados/900001-ana-quimera/compartilhar?periodo=2027",
        "/?busca=nova",
        "/ranking?nome=nova",
    ] {
        let text = app.get(url).await.assert_ok().text().to_owned();
        assert!(
            !["222200", "222300", "GRÁFICA NOVA", "Nova Fictícia"]
                .iter()
                .any(|text_of| text.contains(text_of)),
            "{url}"
        );
    }
    app.get(format!("/deputados/{NOVA}")).await.assert_not_found();
    app.get(format!("/fornecedores/{NEW_COMPANY}")).await.assert_not_found();
    for months in [
        json!({"periodo": "58"}),
        json!({"de": "2027-02", "ate": "2027-03"}),
        json!({"de": "2026-12", "ate": "2027-02"}),
    ] {
        let reply = answer("total", months.clone()).await;
        assert_eq!(reply.texts, [WITHHELD], "{months}");
        let Err(Problem::Question(reason)) = total(serde_json::from_value::<AddEveryone>(months)?).await else {
            panic!("the MCP answered");
        };
        assert_eq!(reason, WITHHELD);
    }

    // The table arrives, and the next run brings everything.
    add_table_of_2027().await?;
    let run = ingest(&app, "2027-05-29", true).await;
    assert_eq!((run.status, run.alerts), (RunStatus::Published, vec![]));
    assert!(
        seen(&app)
            .await
            .starts_with("default 2026, until 2027-05\nhome 2027-01 44100, quota 5000000 now")
    );

    Ok(())
}

#[laravel::test]
async fn with_the_new_table_the_new_legislature_begins(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    walk(&app, &JANUARY, true).await?;
    let unsettled = "! Ainda não há mês com dados completos nesse período.";
    let days = [
        (
            "2027-02-01",
            RunStatus::Published,
            2025,
            "2027-02",
            "2026-10 43000",
            unsettled,
        ),
        (
            "2027-02-28",
            RunStatus::Published,
            2025,
            "2027-02",
            "2026-11 43000",
            unsettled,
        ),
        (
            "2027-03-01",
            RunStatus::Unchanged,
            2025,
            "2027-02",
            "2026-11 43000",
            unsettled,
        ),
        (
            "2027-03-31",
            RunStatus::Published,
            2026,
            "2027-03",
            "2026-12 44000",
            unsettled,
        ),
        // February settles, but it has fewer than the 90 days of the comparison.
        (
            "2027-05-29",
            RunStatus::Published,
            2026,
            "2027-05",
            "2027-01 44100",
            "Ninguém entrou na comparação em fevereiro de 2027. É preciso ter pelo menos 90 dias no cargo em meses consolidados, e até agora esse período só tem 28.",
        ),
        (
            "2027-08-28",
            RunStatus::Published,
            2026,
            "2027-08",
            "2027-01 44100",
            "Ninguém entrou na comparação de fevereiro a abril de 2027. É preciso ter pelo menos 90 dias no cargo em meses consolidados, e até agora esse período só tem 89.",
        ),
    ];
    for (day, status, year, until, home, chat) in days {
        let expected = format!(
            "default {year}, until {until}
             home {home}, quota 5000000 now
             ranking {year} 513, 2027 0, 2027 0
             chat Ana Quimera foi quem mais usou a cota em {year}: R$ 110,00.
             chat 2027 {chat}"
        );
        walk(&app, &[(day, status, &expected)], true).await?;
    }

    let short = rank(serde_json::from_value(json!({"periodo": "58"}))?).await.unwrap();
    assert_eq!(short.resposta.deputados_comparados, 0);
    assert!(
        short.avisos.contains(
            &"É preciso ter pelo menos 90 dias no cargo em meses consolidados, e até agora esse período só tem 89."
                .to_owned()
        )
    );

    // The page gives the same reason, whatever the filters are, and only when the months are too few.
    let reason = "É preciso ter pelo menos 90 dias no cargo em meses consolidados, e até agora esse período só tem 89.";
    for filters in ["", "&uf=SP", "&nome=ninguem"] {
        app.get(format!("/ranking?periodo=58{filters}"))
            .await
            .assert_inertia()
            .equals("compared", 0)
            .equals("whyNobody", reason);
    }
    for filters in ["", "&uf=SP", "&nome=ninguem"] {
        app.get(format!("/ranking?periodo=2026{filters}"))
            .await
            .assert_inertia()
            .equals("compared", 513)
            .equals("whyNobody", Value::Null);
    }

    // May settles, and the 58th has a ranking and takes the home page.
    let expected = "default 2026, until 2027-08
         home 2027-05 555500, quota 5000000 now
         ranking 2026 513, 2027 513, 2027 513
         chat Ana Quimera foi quem mais usou a cota em 2026: R$ 110,00.
         chat 2027 Nova Fictícia foi quem mais usou a cota de fevereiro a maio de 2027: R$ 3.333,00.";
    walk(&app, &[("2027-08-29", RunStatus::Published, expected)], true).await?;

    for (period, used_cents, base_quota_cents) in [
        ("57", 44_100, 37 * SP_2023 + 11 * SP_2026),
        ("2027", 222_200, 4 * SP_2027),
        ("58", 222_200, 4 * SP_2027),
    ] {
        app.get(format!("/deputados/900001-ana-quimera?periodo={period}"))
            .await
            .assert_inertia()
            .equals("usage.usedCents", used_cents)
            .equals("usage.baseQuotaCents", base_quota_cents);
    }
    app.get(format!("/deputados/{NOVA}-nova-ficticia"))
        .await
        .assert_inertia()
        .equals("usage.usedCents", 333_300);
    app.get(format!("/fornecedores/{NEW_COMPANY}")).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_file_of_2027_may_only_be_missing_in_january(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    for day in ["2027-01-01", "2027-01-31"] {
        let run = ingest(&app, day, false).await;
        assert_eq!(
            (run.status, run.alerts),
            (RunStatus::Published, vec![Alert::MissingFile { year: 2027 }]),
            "{day}"
        );
    }
    let before = snapshots::current().await?.unwrap().id;

    let run = ingest(&app, "2027-02-01", false).await;

    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(
        run.reason.as_deref(),
        Some("2027: the Chamber answered with status 404")
    );
    assert_eq!(snapshots::current().await?.unwrap().id, before);

    Ok(())
}

/// Only the end of the tables is tolerated.
#[laravel::test]
async fn a_table_that_is_missing_or_incomplete_before_the_end_stops_everything(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    ingest(&app, "2027-01-31", true).await;
    let before = snapshots::current().await?.unwrap().id;
    add_table_of_2027().await?;

    for (break_it, repair, reason) in [
        (
            "DELETE FROM base_quotas WHERE state = 'SP' AND valid_from = '2027-02-01'",
            "INSERT INTO base_quotas (state, monthly_cents, valid_from) VALUES ('SP', 5000000, '2027-02-01')",
            "SP has no base quota for 2027-02",
        ),
        (
            "UPDATE base_quotas SET valid_until = '2024-05-31' WHERE valid_from = '2023-02-01'",
            "UPDATE base_quotas SET valid_until = '2026-02-28' WHERE valid_from = '2023-02-01'",
            "SP has no base quota for 2024-06",
        ),
    ] {
        db::default_connection()?.query(break_it).statement().await?;
        let run = ingest(&app, "2027-02-01", true).await;
        assert_eq!((run.status, run.reason.as_deref()), (RunStatus::Failed, Some(reason)));
        assert_eq!(snapshots::current().await?.unwrap().id, before);
        db::default_connection()?.query(repair).statement().await?;
    }
    assert_eq!(ingest(&app, "2027-02-01", true).await.status, RunStatus::Published);

    Ok(())
}
