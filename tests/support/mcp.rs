#![allow(dead_code)]

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The tools, each with a question that the data of [`crate::site`] answer.
pub fn questions(deputy: i32, other: i32, cnpj: &str) -> [(&'static str, Value); 9] {
    [
        ("buscar_deputados", json!({"nome": "quimera"})),
        ("ranking", json!({"de": "2023-05", "ate": "2023-06"})),
        ("uso_do_deputado", json!({"id": deputy, "periodo": "2023"})),
        ("comparar_deputados", json!({"ids": [deputy, other]})),
        ("despesas_do_deputado", json!({"id": deputy, "periodo": "57"})),
        ("total_geral", json!({})),
        ("buscar_fornecedores", json!({"nome_ou_cnpj": cnpj})),
        ("fornecedor", json!({"cnpj": cnpj})),
        ("metodologia", json!({"assunto": "conta"})),
    ]
}

pub fn request(app: &Application, body: impl Into<String>) -> laravel::testing::TestRequest {
    app.post("/mcp")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", "2025-06-18")
        .body(body.into())
}

pub async fn call(app: &Application, tool: &str, arguments: &Value) -> TestResponse {
    let message = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    });

    request(app, message.to_string()).await
}
