//! Stands in for the API of the AI. No test calls the real one.
#![allow(dead_code)]

use laravel::http::client::{self, FakeResponse};
use serde_json::{Value, json};

pub const API: &str = "https://api.anthropic.com/v1/messages";
pub const KEY: &str = "chave-de-teste";

/// An answer that chooses this tool.
pub fn chooses(tool: &str, input: &Value) -> FakeResponse {
    says(
        "tool_use",
        &json!([{"type": "tool_use", "id": "t", "name": tool, "input": input}]),
    )
}

pub fn says(stop_reason: &str, content: &Value) -> FakeResponse {
    client::response().header("request-id", "req_1").json(json!({
        "type": "message",
        "role": "assistant",
        "stop_reason": stop_reason,
        "content": content,
        "usage": {"input_tokens": 4000, "output_tokens": 60}
    }))
}

/// An error, whose text quotes the question as the real one could.
pub fn refuses(status: u16, quoted: &str) -> FakeResponse {
    client::response()
        .status(status)
        .header("request-id", "req_1")
        .json(json!({"type": "error", "error": {"type": "any", "message": quoted}}))
}
