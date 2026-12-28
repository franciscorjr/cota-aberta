//! What happens once the Chamber stops listing someone, and a person accepts it, with invented data.

#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::ingestion::runs::{Run, RunStatus};
use app::services::questions::deputies::{UseOfDeputy, use_of_deputy};
use chamber::{Registry, Row};
use laravel::testing::prelude::*;
use laravel::{context, db, storage};
use site::{ANA, BRUNO, FEBRUARY, deputy, expense, registry};

const BASE_QUOTA_SP: i64 = 4_283_733;
const ANA_PAGE: &str = "/deputados/900001-ana-inventada";
const ACCEPT: &str = "registry:accept-missing 900001 --reason='seen in the official gazette'";

/// Both use the same, and Ana goes on having expenses after the Chamber stops listing her.
fn expenses() -> Vec<Row> {
    let mut rows = Vec::new();
    for id in [ANA, BRUNO] {
        rows.push(expense(id, "2023-05", "100.00", &[]));
        rows.push(expense(id, "2024-03", "200.00", &[]));
        rows.push(expense(id, "2024-05", "30.00", &[]));
    }
    rows.push(expense(ANA, "2024-06", "7.00", &[("numSubCota", "1")]));

    rows
}

fn chamber(missing: &[i32]) -> Registry {
    let person = |id, name| (id, deputy(id, name, "SP", &[(FEBRUARY, "Exercício", "AAA")]));
    let mut registry = registry(&[person(ANA, "Ana Inventada"), person(BRUNO, "Bruno Inventado")]);
    for id in missing {
        registry.0.remove(id);
    }

    registry
}

async fn ingest(app: &Application, day: &str, missing: &[i32]) -> Run {
    let run = site::ingest(app, &format!("{day}T09:00:00Z"), &chamber(missing), &expenses()).await;
    context::forget_hidden("snapshot:current");

    run
}

fn reason(ids: &str) -> Option<String> {
    Some(format!(
        "the registry was rejected: deputies of the published version are missing: [{ids}]"
    ))
}

#[laravel::test]
async fn someone_accepted_counts_until_the_last_check_with_them(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    assert_eq!(ingest(&app, "2024-04-20", &[]).await.status, RunStatus::Published);
    app.command(ACCEPT)
        .await
        .assert_failed()
        .assert_error_output_contains("wasn't rejected because deputy 900001 is missing");
    // Nothing changes, but it is another check with her in the list.
    ingest(&app, "2024-05-10", &[]).await;

    // Without anyone accepting it, the version on the air stays.
    let run = ingest(&app, "2024-12-23", &[ANA]).await;
    assert_eq!((run.status, run.reason), (RunStatus::Rejected, reason("900001")));
    app.command("registry:accept-missing 900002 --reason=checked")
        .await
        .assert_failed();
    app.command("registry:accept-missing 900001").await.assert_failed();
    app.command(ACCEPT)
        .await
        .assert_successful()
        .assert_output_contains("Deputy 900001: Ana Inventada.")
        .assert_output_contains("Last listed by the Chamber on 2024-05-10.")
        .assert_output_contains("Days in office until then: 465.")
        .assert_error_output_contains("Nothing was recorded.");
    app.assert_database_empty("missing_deputies").await;
    app.command(&format!("{ACCEPT} --confirm")).await.assert_successful();
    app.command(&format!("{ACCEPT} --confirm"))
        .await
        .assert_failed()
        .assert_error_output_contains("already accepted");
    app.assert_database_has(
        "missing_deputies",
        json!({ "deputy_id": ANA, "last_listed_on": "2024-05-10", "reason": "seen in the official gazette" }),
    )
    .await;

    let run = ingest(&app, "2024-12-24", &[ANA]).await;
    assert_eq!((run.status, run.reason), (RunStatus::Published, None));
    app.command("expenses:status")
        .await
        .assert_output_contains("Deputy 900001 is kept without being listed since 2024-05-10: seen in the official");

    // January to April, and ten days of May. June has only an expense.
    let base_quota_cents = 4 * BASE_QUOTA_SP + (BASE_QUOTA_SP * 10 + 15) / 31;
    app.get(format!("{ANA_PAGE}?periodo=2024"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("lastListedOn", "2024-05-10")
        .equals("laterCents", 700)
        .equals("usedCents", 23_700)
        .equals("usage.usedCents", 23_000)
        .equals("usage.baseQuotaCents", base_quota_cents)
        .equals("usage.exerciseDays", 31 + 29 + 31 + 30 + 10)
        .equals("usage.position", 1)
        .equals("terms", json!([{ "firstDay": "2023-02-01", "lastDay": "2024-05-10" }]))
        .satisfies("categories", |categories: Vec<serde_json::Value>| {
            categories
                .iter()
                .filter_map(|category| category["usedCents"].as_i64())
                .sum::<i64>()
                == 23_700
        });
    // The total has everything, and the measures of the ranking don't.
    app.get("/ranking?periodo=2024&por=total&nome=inventada")
        .await
        .assert_inertia()
        .equals("deputies.0.usedCents", 23_000)
        .equals("deputies.0.position", 1);
    app.get("/ranking?periodo=2024")
        .await
        .assert_inertia()
        .equals("totalCents", 46_700);
    app.get("/").await.assert_inertia().equals("overview.usedCents", 66_700);
    app.get(format!("{ANA_PAGE}/despesas?periodo=2024&mes=2024-06"))
        .await
        .assert_inertia()
        .equals("wasInOffice", false)
        .equals("wasListed", false);
    app.get("/deputados/900002-bruno-inventado")
        .await
        .assert_inertia()
        .equals("lastListedOn", json!(null))
        .equals("laterCents", 0);
    let input = json!({ "id": ANA, "periodo": "2024" });
    let answer = use_of_deputy(serde_json::from_value::<UseOfDeputy>(input)?)
        .await
        .unwrap();
    assert_eq!(answer.resposta.total.unwrap().centavos, 23_700);
    assert_eq!(answer.resposta.dias_no_cargo, 131);
    assert!(answer.avisos.contains(
        &"A Câmara deixou de listar Ana Inventada. Os dias no cargo contam até 10/5/2024, a última verificação com esse nome na lista. As despesas dos meses seguintes somam R$ 7,00. Elas entram no total, mas não no percentual, na média nem na posição.".to_owned()
    ));

    // Every other run keeps the same data, and copies it without any change.
    assert_eq!(ingest(&app, "2024-12-25", &[ANA]).await.status, RunStatus::Unchanged);

    Ok(())
}

#[laravel::test]
async fn whoever_comes_back_needs_another_check_to_leave(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    ingest(&app, "2024-05-10", &[]).await;
    ingest(&app, "2024-05-11", &[ANA]).await;
    app.command(&format!("{ACCEPT} --confirm")).await.assert_successful();
    ingest(&app, "2024-05-12", &[ANA]).await;

    // Accepting one never covers another.
    let run = ingest(&app, "2024-05-13", &[ANA, BRUNO]).await;
    assert_eq!((run.status, run.reason), (RunStatus::Rejected, reason("900002")));

    let run = ingest(&app, "2024-05-14", &[]).await;
    assert_eq!(run.status, RunStatus::Published);
    app.get(ANA_PAGE)
        .await
        .assert_inertia()
        .equals("lastListedOn", json!(null))
        .equals("terms", json!([{ "firstDay": "2023-02-01", "lastDay": null }]));
    let returned: i64 = db::query!("SELECT count(*) FROM missing_deputies WHERE returned_at IS NOT NULL")
        .select_one_as()
        .await?
        .unwrap();
    assert_eq!(returned, 1);

    let run = ingest(&app, "2024-05-15", &[ANA]).await;
    assert_eq!((run.status, run.reason), (RunStatus::Rejected, reason("900001")));
    app.command(ACCEPT)
        .await
        .assert_successful()
        .assert_output_contains("Last listed by the Chamber on 2024-05-14.");

    Ok(())
}

/// A rejected import isn't stored, but it says who was still listed.
#[laravel::test]
async fn a_rejected_check_still_counts_for_who_was_listed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    ingest(&app, "2024-05-10", &[]).await;
    ingest(&app, "2024-05-11", &[ANA]).await;
    let run = ingest(&app, "2024-05-12", &[ANA, BRUNO]).await;
    assert_eq!(run.reason, reason("900001, 900002"));

    for (id, day) in [(ANA, "2024-05-10"), (BRUNO, "2024-05-11")] {
        app.command(&format!("registry:accept-missing {id} --reason=checked --confirm"))
            .await
            .assert_successful()
            .assert_output_contains(&format!("Last listed by the Chamber on {day}."));
    }
    assert_eq!(
        ingest(&app, "2024-05-13", &[ANA, BRUNO]).await.status,
        RunStatus::Published
    );

    Ok(())
}
