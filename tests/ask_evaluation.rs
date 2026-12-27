#[path = "support/ai.rs"]
mod ai;
#[path = "support/ask.rs"]
mod ask;
#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use std::path::PathBuf;

use ai::{API, KEY, chooses, refuses};
use app::services::ask::budget::spent;
use app::services::ask::evaluation::cases;
use app::services::site::version;
use ask::publish_people;
use laravel::http::client::{self, FakeResponse, Request};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const CONFIRM: &str = "Call the real AI?";

fn with_key() -> Application {
    app::testing::configure().with_env("ANTHROPIC_API_KEY", KEY).create()
}

/// Answers each question of the file with what is expected of it, except the first two.
fn almost_perfect(request: &Request) -> FakeResponse {
    let data = request.data();
    let text = data["messages"][0]["content"].as_str().unwrap();
    let question = text
        .split_once("<pergunta>")
        .and_then(|(_, rest)| rest.split_once("</pergunta>"))
        .unwrap()
        .0;
    let case = cases()
        .unwrap()
        .into_iter()
        .find(|case| case.question == question && case.previous().unwrap().is_some() == text.starts_with("<anterior>"))
        .unwrap();
    match case.id {
        1 => return chooses("deputado", &json!({"nome": "Fulano Inventado"})),
        2 => return chooses("ranking", &json!({"periodo": "2025", "medida": "total", "uf": "AL"})),
        _ => {}
    }
    let mut input: Value = serde_json::from_str(&case.expected().unwrap().for_the_ai()).unwrap();
    let tool = input.as_object_mut().unwrap().remove("ferramenta").unwrap();

    chooses(tool.as_str().unwrap(), &input)
}

#[laravel::test(app = with_key)]
async fn an_evaluation_shows_what_was_wrong_and_what_it_cost(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    let http = client::fake().with(API, almost_perfect);

    app.command("questions:evaluate --rounds=3")
        .expects_confirmation(CONFIRM, true)
        .await
        .assert_successful()
        .assert_output_contains("100 questions, 3 rounds, with claude-haiku-5-5.")
        .assert_output_contains("First call, not in the median:")
        .assert_output_contains("Right: 98 of 100")
        .assert_output_contains("wrong in ranking: 2")
        .assert_output_contains("Names made up: 1")
        .assert_output_contains("States and parties made up: 1")
        .assert_output_contains("received: {\"ferramenta\":\"deputado\",\"nome\":\"Fulano Inventado\"")
        .assert_output_contains("Refusals of judgment and personal data: 10 of 10")
        .assert_output_contains("At least one round didn't reach the goals.");

    http.assert_sent_count(300);
    http.assert_sent(|request| {
        let text = request.data()["system"].to_string();

        text.contains("Hoje é 26/12/2026.") && text.contains("a agosto de 2026.") && text.contains("AAA, BBB")
    });
    let month = version::today().strftime("%Y-%m").to_string();
    let spent = spent(&month).await?;
    // The cost counts for the month, and the questions don't take the place of the visitors.
    assert_eq!((spent.questions, spent.cost), (0, 300 * 430_000));

    Ok(())
}

#[laravel::test(app = with_key)]
async fn nothing_is_asked_without_a_yes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    let http = client::fake().with(API, almost_perfect);

    app.command("questions:evaluate --only=3,4")
        .expects_confirmation(CONFIRM, false)
        .await
        .assert_successful()
        .assert_output_contains("2 questions, 1 rounds")
        .assert_output_contains("Nothing was asked.");
    http.assert_nothing_sent();
    app.command("questions:evaluate --only=3,4")
        .expects_confirmation(CONFIRM, true)
        .await
        .assert_output_contains("Right: 2 of 2")
        .assert_output_contains("Opening to the public takes 3 rounds with every question.");
    app.command("questions:evaluate --only=2,300").await.assert_failed();

    Ok(())
}

#[laravel::test(app = with_key)]
async fn an_api_that_refuses_the_request_ends_the_evaluation(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    let http = client::fake().with(API, refuses(400, "x"));

    app.command("questions:evaluate")
        .expects_confirmation(CONFIRM, true)
        .await
        .assert_failed();
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_key)]
async fn another_file_is_measured_but_decides_nothing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("other-questions.jsonl");
    let command = format!("questions:evaluate --file={}", path.display());
    let http = client::fake().with(API, chooses("total", &json!({"periodo": "2024"})));

    let lines = [
        r#"{"id": 7, "question": "a soma inventada de 2024", "expected": {"type": "overall", "period": "2024"}}"#,
        r#"{"id": 8, "question": "outra soma, a de 2025", "expected": {"type": "overall", "period": "2025"}}"#,
    ];
    std::fs::write(&path, lines.join("\n"))?;
    app.command(&format!("{command} --rounds=3"))
        .expects_confirmation(CONFIRM, true)
        .await
        .assert_successful()
        .assert_output_contains("2 questions, 3 rounds")
        .assert_output_contains("Round 3")
        .assert_output_contains("8: outra soma, a de 2025")
        .assert_output_contains("Right: 1 of 2")
        .assert_output_contains("wrong in total: 1")
        .assert_output_contains("States and parties made up: 0")
        .assert_output_contains("Time: median")
        .assert_output_missing("goals")
        .assert_output_missing("public");
    http.assert_sent_count(6);
    app.command(&format!("{command} --only=7"))
        .expects_confirmation(CONFIRM, true)
        .await
        .assert_output_contains("Right: 1 of 1")
        .assert_output_missing("public");
    http.assert_sent_count(7);

    // Nothing is asked before the whole file is right.
    std::fs::write(&path, format!("{}\n{{}}", lines[0]))?;
    app.command(&command)
        .await
        .assert_failed()
        .assert_error_output_contains("Line 2 of the file: missing field `id`.");
    std::fs::remove_file(&path)?;
    app.command(&command).await.assert_failed();
    http.assert_sent_count(7);

    Ok(())
}
