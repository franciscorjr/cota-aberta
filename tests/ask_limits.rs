#[path = "support/ai.rs"]
mod ai;
#[path = "support/ask.rs"]
mod ask;
#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use ai::{API, KEY, chooses, refuses, says};
use app::services::ask::asking::{Asked, ask};
use app::services::ask::budget::{self, Spent, reserve, spent};
use app::services::ask::reply::{Kind, Reply};
use app::services::ask::usage::{Line, of_month};
use ask::publish_people;
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;
use laravel::{cache, storage};
use serde_json::json;

const NETWORK: &str = "192.0.2.1";
/// What the simulated answers use: 4,000 tokens in and 60 out.
const COST: i64 = 4000 * 100 + 60 * 500;

fn with(settings: &[(&'static str, &str)]) -> Application {
    settings
        .iter()
        .fold(
            app::testing::configure().with_env("ANTHROPIC_API_KEY", KEY),
            |app, (name, value)| app.with_env(*name, *value),
        )
        .create()
}

fn with_key() -> Application {
    with(&[])
}

fn three_a_day() -> Application {
    with(&[("ASK_DAILY_LIMIT", "3")])
}

/// Less than two questions, counting the most each can cost.
fn almost_nothing() -> Application {
    with(&[("ASK_MONTHLY_BUDGET_CENTS", "1"), ("ASK_INPUT_PRICE", "0.4")])
}

async fn written(question: &str, network: &str) -> Reply {
    ask(Asked::Written(question.into()), None, network).await
}

fn total() -> HttpFake {
    client::fake().with(API, chooses("total", &json!({"periodo": "2023"})))
}

async fn month() -> Spent {
    spent("2024-12").await.unwrap()
}

async fn start(app: &Application) {
    app.travel_to("2024-12-24T12:00:00Z".parse::<Timestamp>().unwrap());
    publish_people(app).await;
    app.travel_to("2024-12-24T12:00:00Z".parse::<Timestamp>().unwrap());
}

#[laravel::test(app = with_key)]
async fn a_question_goes_from_the_ai_to_the_numbers(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();

    let reply = written("quanto todos usaram em 2023?", NETWORK).await;

    assert_eq!(reply.kind, Kind::Answer);
    assert_eq!(reply.understood.as_deref(), Some("todos os deputados, 2023"));
    http.assert_sent(|request| {
        let text = request.data().to_string();

        request.has_header("x-api-key", KEY)
            && text.contains("<pergunta>quanto todos usaram em 2023?</pergunta>")
            && text.contains("Hoje é 24/12/2024. Os dados completos vão de fevereiro de 2023 a agosto de 2024.")
            && text.contains("Partidos: AAA, BBB, ")
    });
    assert_eq!(
        month().await,
        Spent {
            questions: 1,
            cost: COST
        }
    );
    let lines = of_month(date(2024, 12, 1)).await?;
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].tool.as_str(), lines[0].outcome.as_str()), ("total", "answer"));
    assert_eq!((lines[0].input_tokens, lines[0].output_tokens), (4000, 60));
    app.command("questions:usage")
        .await
        .assert_successful()
        .assert_output_contains("Questions in 2024-12: 1.")
        .assert_output_contains("Estimated cost: US$ 0.0005 of US$ 5.00.");

    Ok(())
}

#[laravel::test(app = with_key)]
async fn the_same_question_is_read_once_a_day(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();

    // Nor does it count for the limit of the visitor.
    for _ in 0..8 {
        assert_eq!(written("quanto usaram?", NETWORK).await.kind, Kind::Answer);
    }
    http.assert_sent_count(1);
    let previous = serde_json::from_value(json!({"ferramenta": "total", "periodo": "57"}))?;
    ask(Asked::Written("quanto usaram?".into()), Some(previous), NETWORK).await;
    http.assert_sent_count(2);
    app.travel(1.day());
    written("quanto usaram?", NETWORK).await;
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = with_key)]
async fn a_visitor_has_few_questions_with_the_ai_and_more_without_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();
    let ready = || Asked::Ready(serde_json::from_value(json!({"ferramenta": "total"})).unwrap());

    for number in 0..5 {
        assert_eq!(written(&format!("pergunta {number}"), NETWORK).await.kind, Kind::Answer);
    }
    let reply = written("pergunta 6", NETWORK).await;
    assert_eq!(reply.kind, Kind::Limited);
    assert!(reply.texts[0].starts_with("Você fez muitas perguntas"));
    http.assert_sent_count(5);
    assert_eq!(written("pergunta 6", "192.0.2.2").await.kind, Kind::Answer);

    // 6 of the 60 are gone.
    for _ in 0..54 {
        assert_eq!(ask(ready(), None, NETWORK).await.kind, Kind::Answer);
    }
    assert_eq!(ask(ready(), None, NETWORK).await.kind, Kind::Limited);
    assert_eq!(month().await.questions, 6);

    // 30 a day, whatever the minutes.
    let mut answered = 5;
    for number in 0..60 {
        app.travel(1.minute());
        let reply = written(&format!("outra {number}"), NETWORK).await;
        answered += i32::from(reply.kind == Kind::Answer);
    }
    assert!((30..=32).contains(&answered), "{answered}");

    Ok(())
}

#[laravel::test(app = three_a_day)]
async fn the_limit_of_the_day_is_of_the_whole_site(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();

    for number in 0..3 {
        let reply = written(
            "quanto usaram? ".repeat(number + 1).trim(),
            &format!("192.0.2.{number}"),
        )
        .await;
        assert_eq!(reply.kind, Kind::Answer);
    }
    let reply = written("e agora?", "192.0.2.9").await;
    assert_eq!(reply.kind, Kind::Unavailable);
    assert!(reply.texts[0].starts_with("As perguntas estão indisponíveis agora."));
    http.assert_sent_count(3);
    // What was already read goes on being answered, and so does what needs no AI.
    assert_eq!(written("quanto usaram?", "192.0.2.9").await.kind, Kind::Answer);
    app.travel(1.day());
    assert_eq!(written("e agora?", "192.0.2.9").await.kind, Kind::Answer);

    Ok(())
}

#[laravel::test(app = three_a_day)]
async fn simultaneous_questions_do_not_go_over_the_limits_together(_app: Application) -> laravel::Result<()> {
    let settings = laravel::config();
    let config = settings.section::<app::config::ask::Ask>();
    let today = date(2024, 12, 24);
    let (a, b, c, d, e) = tokio::join!(
        reserve(config, today, 10),
        reserve(config, today, 10),
        reserve(config, today, 10),
        reserve(config, today, 10),
        reserve(config, today, 10),
    );

    let mut places: Vec<_> = [a?, b?, c?, d?, e?].into_iter().flatten().collect();
    assert_eq!(places.len(), 3);
    assert_eq!(month().await, Spent { questions: 3, cost: 30 });
    // The place is used, whatever it cost.
    places.pop().unwrap().settle(0).await?;
    assert_eq!(month().await.cost, 20);
    assert!(reserve(config, today, 10).await?.is_none());

    Ok(())
}

#[laravel::test(app = almost_nothing)]
async fn the_questions_stop_before_the_budget_is_over(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();

    let mut answered = 0;
    while written(&format!("pergunta {answered}"), &format!("192.0.2.{answered}"))
        .await
        .kind
        == Kind::Answer
    {
        answered += 1;
        assert!(answered < 20);
    }
    let cost = month().await.cost;
    assert!(answered > 0);
    assert!(cost <= budget::CENT, "{cost}");
    http.assert_sent_count(answered);
    app.travel(8.days());
    assert_eq!(written("em janeiro", "192.0.2.99").await.kind, Kind::Answer);

    Ok(())
}

#[laravel::test(app = with_key)]
async fn when_the_ai_fails_only_the_questions_stop(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;

    for (number, status) in [400, 401, 402, 429, 500, 529].into_iter().enumerate() {
        let _http = client::fake().with(API, refuses(status, "x"));
        let reply = written("quanto usaram?", &format!("192.0.2.{number}")).await;
        assert_eq!(reply.kind, Kind::Unavailable, "{status}");
        assert_eq!(reply.links[0].url, "/ranking");
    }
    // Nothing was charged.
    assert_eq!(month().await, Spent { questions: 6, cost: 0 });
    {
        let _http = client::fake().with(API, client::failed_connection());
        assert_eq!(written("quanto usaram?", NETWORK).await.kind, Kind::Unavailable);
    }
    // Nobody knows what this one cost, so all that was reserved counts.
    assert!(month().await.cost > COST);

    let _http = client::fake().with(API, says("refusal", &json!([])));
    assert_eq!(written("quanto usaram?", "192.0.2.50").await.kind, Kind::NotUnderstood);
    app.get("/ranking").await.assert_ok();
    app.command("questions:usage")
        .await
        .assert_output_contains("Not understood: 1.")
        .assert_output_contains("Errors: 7.");

    Ok(())
}

#[laravel::test]
async fn without_a_key_only_what_needs_the_ai_stops(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let http = total();

    assert_eq!(written("quanto usaram?", NETWORK).await.kind, Kind::Unavailable);
    http.assert_nothing_sent();
    let ready = serde_json::from_value(json!({"ferramenta": "total"}))?;
    assert_eq!(ask(Asked::Ready(ready), None, NETWORK).await.kind, Kind::Answer);

    Ok(())
}

#[laravel::test(app = with_key)]
async fn what_the_ai_makes_up_is_dropped_and_personal_data_never_leaves(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;

    let http = client::fake().with(API, chooses("deputado", &json!({"nome": "Luciana Amostra"})));
    for _ in 0..2 {
        assert_eq!(written("e a Luciana?", NETWORK).await.kind, Kind::NotUnderstood);
    }
    // What wasn't understood is not kept.
    http.assert_sent_count(2);
    assert_eq!(written("e a Luciana Amostra?", NETWORK).await.kind, Kind::Answer);
    drop(http);

    let http = client::fake().with(API, chooses("fornecedor", &json!({"fornecedor": "Companhia Fantasma"})));
    assert_eq!(written("quem recebeu?", NETWORK).await.kind, Kind::NotUnderstood);
    http.assert_sent_count(1);
    drop(http);

    // Never an answer without the filter either.
    for made_up in [json!({"uf": "AL"}), json!({"partido": "x"})] {
        let _http = client::fake().with(API, chooses("ranking", &made_up));
        assert_eq!(
            written("quem usou mais?", "203.0.113.77").await.kind,
            Kind::NotUnderstood
        );
    }
    let http = client::fake().with(API, chooses("ranking", &json!({"uf": "nenhum", "partido": "\n"})));
    assert_eq!(written("quem usou mais?", "203.0.113.77").await.kind, Kind::Answer);
    http.assert_sent_count(1);
    for question in ["CPF 111.444.777-35", "ligue (11) 91234-5678", "fulana@example.com"] {
        let reply = written(question, NETWORK).await;
        assert_eq!(reply.kind, Kind::Unsent);
        assert!(!serde_json::to_string(&reply)?.contains(question));
    }
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_key)]
async fn the_record_has_only_counts(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    start(&app).await;
    let _http = total();

    written("quanto usaram?", NETWORK).await;
    written("111.444.777-35", NETWORK).await;

    let lines = of_month(date(2024, 12, 1)).await?;
    assert_eq!(
        lines[0],
        Line {
            tool: "none".into(),
            outcome: "unsent".into(),
            questions: 1,
            input_tokens: 0,
            output_tokens: 0,
            waited: 0,
        }
    );
    assert!(of_month(date(2025, 1, 1)).await?.is_empty());
    assert_eq!(cache::get::<String>("quanto usaram?").await?, None);

    Ok(())
}
