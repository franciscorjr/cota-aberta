mod support;

use app::services::questions::methodology::{ExplainSubject, explain};
use laravel::testing::prelude::*;
use laravel::{Application, db};
use serde_json::Value;

const PAGE: &str = "/metodologia";

#[laravel::test]
async fn the_methodology_has_the_numbers_the_site_uses(app: Application) -> laravel::Result<()> {
    let quotas: Vec<(i64,)> = db::query!("SELECT monthly_cents FROM base_quotas").select_as().await?;

    app.get(PAGE)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Methodology")
        .url(PAGE)
        .equals("settledAfterDays", 90)
        .equals("minExerciseDays", 90)
        .equals(
            "example",
            json!({
                "ofState": "de Goiás", "year": 2025, "months": 12, "monthlyCents": 4_130_086,
                "usedCents": 37_360_000, "baseQuotaCents": 49_561_032, "share": 754
            }),
        )
        .equals(
            "quotas.columns",
            json!([{ "since": [2023, 2], "until": [2026, 2] }, { "since": [2026, 3], "until": null }]),
        )
        .has_count("quotas.states", 27)
        .satisfies("quotas.states", |states: Vec<Value>| {
            let mut shown: Vec<i64> = states
                .iter()
                .flat_map(|state| state["cents"].as_array().unwrap())
                .map(|cents| cents.as_i64().unwrap())
                .collect();
            let mut stored: Vec<i64> = quotas.iter().map(|(cents,)| *cents).collect();
            shown.sort_unstable();
            stored.sort_unstable();
            let goias = states.iter().find(|state| state["name"] == "Goiás").unwrap();

            shown == stored && goias["cents"] == json!([4_130_086, 4_697_973])
        });

    Ok(())
}

#[laravel::test]
async fn without_a_contact_there_is_nobody_to_write_to(app: Application) {
    app.get(PAGE).await.assert_inertia().equals("contact", json!(null));
}

fn with_owner_only() -> Application {
    app::testing::configure()
        .with_env("SITE_OWNER", "Pessoa Inventada")
        .create()
}

#[laravel::test(app = with_owner_only)]
async fn an_owner_without_an_address_is_not_a_contact(app: Application) {
    app.get(PAGE).await.assert_inertia().equals("contact", json!(null));
}

fn with_contact() -> Application {
    app::testing::configure()
        .with_envs([
            ("SITE_OWNER", "Pessoa Inventada"),
            ("CONTACT_EMAIL", "contato@example.com"),
        ])
        .create()
}

#[laravel::test(app = with_contact)]
async fn the_contact_comes_from_the_configuration(app: Application) {
    app.get(PAGE).await.assert_inertia().equals(
        "contact",
        json!({ "email": "contato@example.com", "owner": "Pessoa Inventada" }),
    );
}

#[tokio::test]
async fn the_questions_are_explained_only_while_the_site_answers_them() {
    for (mode, is_explained) in [("off", false), ("preview", true), ("on", true)] {
        let app = app::testing::configure().with_env("ASK_MODE", mode).create();
        app.get(PAGE)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("explainsQuestions", is_explained);
    }
}

#[tokio::test]
async fn the_privacy_text_speaks_of_the_questions_only_while_they_are_answered() {
    for (mode, texts) in [("off", 1), ("preview", 3), ("on", 3)] {
        let app = app::testing::configure().with_env("ASK_MODE", mode).create();
        let texts_of = async |subject: &str| {
            let subject = ExplainSubject {
                assunto: subject.into(),
            };

            explain(subject).await.ok().unwrap().resposta.textos
        };
        let privacy = app
            .scope(async || {
                support::publish_empty().await;
                texts_of("privacidade").await
            })
            .await;

        assert_eq!(privacy.len(), texts, "{mode}");
        assert_eq!(privacy.iter().any(|text| text.contains("Anthropic")), mode != "off");
    }
}
