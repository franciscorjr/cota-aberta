#[path = "support/ai.rs"]
mod ai;

use ai::{API, KEY, chooses, refuses, says};
use app::services::ask::api::{Failure, Reading, Usage, read};
use app::services::ask::interpretation::{Interpretation, Ranking};
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::json;

const USAGE: Usage = Usage {
    input_tokens: 4000,
    output_tokens: 60,
};

async fn ask() -> Result<Reading, Failure> {
    read(&KEY.parse().unwrap(), &json!({"model": "modelo"})).await
}

fn refused(status: u16) -> Result<Reading, Failure> {
    Err(Failure::Refused {
        status,
        request_id: Some("req_1".into()),
    })
}

fn count(http: &HttpFake) -> usize {
    http.sent().len()
}

#[laravel::test]
async fn the_request_has_the_key_and_the_version(_app: Application) {
    let http = client::fake().with(API, chooses("ranking", &json!({"periodo": "2025"})));

    let reading = ask().await.unwrap();

    assert_eq!(
        reading,
        Reading {
            interpretation: Some(Interpretation::Ranking(Ranking {
                periodo: Some("2025".into()),
                ..Ranking::default()
            })),
            usage: USAGE,
        }
    );
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url() == API
            && request.has_header("x-api-key", KEY)
            && request.has_header("anthropic-version", "2023-06-01")
            && request.data() == json!({"model": "modelo"})
    });
}

#[laravel::test]
async fn anything_but_one_finished_call_is_not_understood_but_is_paid(_app: Application) {
    let call = json!({"type": "tool_use", "id": "a", "name": "total", "input": {}});
    for (name, answer) in [
        ("text", says("end_turn", &json!([{"type": "text", "text": "R$ 10"}]))),
        (
            "text that says it is a tool",
            says("tool_use", &json!([{"type": "text", "text": "a"}])),
        ),
        ("two tools", says("tool_use", &json!([call, call]))),
        ("cut", says("max_tokens", &json!([call]))),
        ("refusal", says("refusal", &json!([]))),
        ("unknown tool", chooses("apagar", &json!({}))),
        ("unknown field", chooses("total", &json!({"quantidade": 1}))),
        ("an identifier", chooses("deputado", &json!({"nome": "Ana", "id": 1}))),
    ] {
        let _http = client::fake().with(API, answer);

        assert_eq!(
            ask().await,
            Ok(Reading {
                interpretation: None,
                usage: USAGE,
            }),
            "{name}"
        );
    }
}

#[laravel::test]
async fn a_busy_api_is_asked_once_more(_app: Application) {
    for status in [429, 500, 529] {
        let http = client::fake().with(
            API,
            client::sequence()
                .push(refuses(status, "ocupada"))
                .push(chooses("total", &json!({}))),
        );
        assert!(ask().await.unwrap().interpretation.is_some(), "{status}");
        assert_eq!(count(&http), 2);
        drop(http);

        let http = client::fake().with(API, refuses(status, "ocupada"));
        assert_eq!(ask().await, refused(status));
        assert_eq!(count(&http), 2);
    }
}

#[laravel::test]
async fn a_wait_that_does_not_fit_is_not_made(_app: Application) {
    let http = client::fake().with(
        API,
        client::response()
            .status(429)
            .header("request-id", "req_1")
            .header("Retry-After", "30"),
    );

    assert_eq!(ask().await, refused(429));
    assert_eq!(count(&http), 1);
}

#[laravel::test]
async fn the_other_errors_are_final(_app: Application) {
    for status in [400, 401, 402, 403, 404, 413] {
        let http = client::fake().with(API, refuses(status, "não"));

        assert_eq!(ask().await, refused(status));
        assert_eq!(count(&http), 1);
    }

    let http = client::fake().with(API, client::failed_connection());
    assert_eq!(ask().await, Err(Failure::Unreachable));
    assert_eq!(count(&http), 1);
    drop(http);

    let _http = client::fake().with(API, "<html>");
    assert_eq!(ask().await, Err(Failure::Unreadable { request_id: None }));
}
