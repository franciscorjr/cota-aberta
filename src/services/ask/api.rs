//! The call to the API of Anthropic. Nothing that it says about an error leaves this file, because it
//! can quote the question.

use std::time::Duration;

use laravel::http::client::{self, Error};
use serde::Deserialize;
use serde_json::Value;

use super::interpretation::Interpretation;
use crate::config::ask::Secret;

const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2023-06-01";
/// Of both attempts together.
pub const LONGEST_CALL: Duration = Duration::from_secs(10);
pub const ATTEMPTS: u32 = 2;
const PAUSE: Duration = Duration::from_millis(300);

/// What the AI understood, if it did, and what that used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub interpretation: Option<Interpretation>,
    pub usage: Usage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Usage {
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// Why there is no answer, with only what can be logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The API refused, and charged nothing.
    Refused {
        status: u16,
        request_id: Option<String>,
    },
    TooSlow,
    /// It couldn't be reached.
    Unreachable,
    /// It answered with something else.
    Unreadable {
        request_id: Option<String>,
    },
}

impl Failure {
    pub fn log(&self) {
        let (reason, status, request_id) = match self {
            Self::Refused { status, request_id } => ("refused", Some(*status), request_id.as_deref()),
            Self::TooSlow => ("too slow", None, None),
            Self::Unreachable => ("unreachable", None, None),
            Self::Unreadable { request_id } => ("unreadable", None, request_id.as_deref()),
        };

        tracing::warn!(reason, status, request_id, "the AI didn't interpret a question");
    }
}

#[derive(Deserialize)]
struct Message {
    stop_reason: Option<String>,
    content: Vec<Block>,
    usage: Usage,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    ToolUse {
        name: String,
        input: Value,
    },
    #[serde(other)]
    Other,
}

/// Sends one request, and once more only if the API was busy and there is still time.
pub async fn read(key: &Secret, request: &Value) -> Result<Reading, Failure> {
    read_within(LONGEST_CALL, key, request).await
}

/// The same with another limit, to measure how long a call can take.
pub async fn read_within(longest: Duration, key: &Secret, request: &Value) -> Result<Reading, Failure> {
    send(URL, longest, key, request).await
}

async fn send(url: &str, longest: Duration, key: &Secret, request: &Value) -> Result<Reading, Failure> {
    let response = client::post(url)
        .header("x-api-key", key.reveal())
        .header("anthropic-version", VERSION)
        .json(request)
        .timeout(longest)
        .total_timeout(longest)
        .retry(ATTEMPTS, PAUSE)
        .retry_when(|error, _| {
            error
                .response()
                .is_some_and(|response| response.status() == 429 || response.status().is_server_error())
        })
        .await
        .map_err(|error| failure(&error))?;
    let request_id = request_id(&response);
    if !response.status().is_success() {
        return Err(Failure::Refused {
            status: response.status().as_u16(),
            request_id,
        });
    }
    let message: Message = response.json().map_err(|_| Failure::Unreadable { request_id })?;

    Ok(Reading {
        usage: message.usage,
        interpretation: interpretation(message),
    })
}

/// Only a finished call of a single tool counts.
fn interpretation(message: Message) -> Option<Interpretation> {
    if message.stop_reason.as_deref() != Some("tool_use") {
        return None;
    }
    let mut calls = message.content.into_iter().filter_map(|block| match block {
        Block::ToolUse { name, input } => Some((name, input)),
        Block::Other => None,
    });
    let (Some((tool, input)), None) = (calls.next(), calls.next()) else {
        return None;
    };

    Interpretation::from_call(&tool, input)
}

fn failure(error: &Error) -> Failure {
    match (error.response(), error.is_timeout()) {
        (Some(response), _) => Failure::Refused {
            status: response.status().as_u16(),
            request_id: request_id(response),
        },
        (None, true) => Failure::TooSlow,
        (None, false) => Failure::Unreachable,
    }
}

fn request_id(response: &client::Response) -> Option<String> {
    response.header("request-id").map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use laravel::Application;

    use super::*;

    fn app() -> Application {
        crate::testing::configure().create()
    }

    /// The time of a fake never passes, so this one is a server that listens and never answers.
    #[laravel::test(app = app)]
    async fn a_call_that_takes_too_long_is_given_up() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());

        let answer = send(&url, Duration::from_millis(50), &"chave".parse().unwrap(), &Value::Null).await;

        assert_eq!(answer, Err(Failure::TooSlow));
    }
}
