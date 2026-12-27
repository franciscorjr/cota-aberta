#[path = "support/ai.rs"]
mod ai;
#[path = "support/ask.rs"]
mod ask;
#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/site.rs"]
mod site;

use ai::{API, chooses, refuses, says};
use ask::publish_people;
use laravel::http::client::{self, FakeResponse, Request};
use laravel::testing::prelude::*;
use laravel::{db, storage};
use serde_json::json;

const MARK: &str = "zzsegredozz";
const KEY: &str = "chave-zzsecretazz";
const VISITOR: [u8; 4] = [192, 0, 2, 77];

fn on() -> Application {
    app::testing::configure()
        .with_env("ASK_MODE", "on")
        .with_env("ANTHROPIC_API_KEY", KEY)
        .with_env("CACHE_STORE", "database")
        .with_env("APP_DEBUG", "false")
        .create()
}

/// Everything in every table, the cache included.
async fn everything_stored() -> laravel::Result<String> {
    let database = db::default_connection()?;
    let tables: Vec<String> = database
        .query("SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public'")
        .select_as()
        .await?;
    let mut text = String::new();
    for table in tables {
        let rows: Vec<String> = database
            .query(db::AssertSqlSafe(format!(
                "SELECT to_jsonb(rows)::text FROM \"{table}\" rows"
            )))
            .select_as()
            .await?;
        for row in rows {
            text += &format!("{row}\n");
        }
    }

    Ok(text)
}

fn breaks(_: &Request) -> FakeResponse {
    panic!("the simulated API broke")
}

/// This file holds a single test, so every line that is logged belongs to it.
#[laravel::test(app = on)]
async fn no_question_and_no_key_is_kept_or_logged(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    let logs = logs::Logs::default();
    tracing::subscriber::set_global_default(logs.clone()).unwrap();

    let send = |kind: &'static str, body: String| {
        app.post("/perguntar")
            .with_ip(VISITOR)
            .header("Origin", "http://localhost")
            .header("Content-Type", kind)
            .body(body)
    };
    let mut answers = String::new();
    let quoted = format!("messages: {MARK} {KEY}");
    for (number, answer) in [
        chooses("ranking", &json!({"periodo": "2023"})),
        chooses("deputado", &json!({"nome": MARK})),
        chooses("deputado", &json!({"nome": "Outra Pessoa"})),
        says("end_turn", &json!([{"type": "text", "text": quoted}])),
        refuses(400, &quoted),
        refuses(401, &quoted),
        refuses(529, &quoted),
        client::response().header("request-id", "req_1").body(quoted.clone()),
    ]
    .into_iter()
    .enumerate()
    {
        app.travel(2.minutes());
        let _http = client::fake().with(API, answer);
        let question = format!("{MARK} {number} quem gastou mais?");
        let anterior = json!({"ferramenta": "ranking", "partido": MARK});
        let body = json!({"pergunta": question, "anterior": anterior}).to_string();
        answers += &send("application/json", body).await.text();
        answers += &send(
            "application/x-www-form-urlencoded",
            format!("pergunta={question}+de+novo"),
        )
        .await
        .text();
    }
    app.travel(2.minutes());
    {
        let _http = client::fake().with(API, breaks);
        let body = json!({"pergunta": format!("{MARK} em pânico")}).to_string();
        let broken = send("application/json", body).await;
        broken.assert_status(500);
        answers += &broken.text();
    }
    for body in [
        format!("{{\"pergunta\":\"{MARK}"),
        json!({MARK: 1}).to_string(),
        json!({"interpretacao": {"ferramenta": MARK}}).to_string(),
        json!({"pergunta": format!("{MARK} 111.444.777-35")}).to_string(),
        json!({"pergunta": MARK.repeat(1000)}).to_string(),
    ] {
        answers += &send("application/json", body).await.text();
    }
    assert!(!answers.contains(KEY));

    let logs = logs.text();
    assert!(
        logs.contains("req_1") && logs.contains("the AI didn't interpret a question"),
        "{logs}"
    );
    // `src/config/logging.rs` drops the lines of the client...
    let ours: Vec<_> = logs
        .lines()
        .filter(|line| !line.starts_with("laravel::http::client"))
        .collect();
    assert!(ours.len() > 20);
    for line in ours {
        for secret in [MARK, KEY, "192.0.2.77"] {
            assert!(!line.contains(secret), "{line}");
        }
    }

    // Only an interpretation may be kept, with the name that was looked up.
    let stored = everything_stored().await?;
    assert!(stored.contains("ask:interpretation:") && stored.contains("not_understood"));
    for secret in [KEY, "192.0.2.77", "quem gastou", "em pânico", "111.444"] {
        assert!(!stored.contains(secret), "{secret}");
    }
    let marked: Vec<_> = stored.lines().filter(|line| line.contains(MARK)).collect();
    assert!(!marked.is_empty());
    for line in marked {
        assert!(
            line.contains("ask:interpretation:") && line.contains("deputado"),
            "{line}"
        );
    }

    Ok(())
}
