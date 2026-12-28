#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/site.rs"]
mod site;

use laravel::storage;
use laravel::testing::prelude::*;
use mcp::{call, questions, request};
use serde_json::{Value, json};
use site::{ANA, BRUNO, FEBRUARY, deputy, expense, publish, registry};

const COMPANY: &str = "12345678000195";

async fn publish_two(app: &Application) {
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(BRUNO, "Bruno Quimera", "AC", &[(FEBRUARY, "Exercício", "BBB")]),
        ),
    ]);
    let expenses = [
        expense(
            ANA,
            "2023-05",
            "100.00",
            &[("numSubCota", "998"), ("txtCNPJCPF", COMPANY)],
        ),
        expense(BRUNO, "2023-06", "300.00", &[]),
    ];
    publish(app, &registry, &expenses).await;
}

fn without_server() -> Application {
    app::testing::configure().with_env("MCP_ENABLED", "false").create()
}

#[laravel::test]
async fn a_client_with_a_handshake_asks_without_a_session(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    let hello = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "teste", "version": "1"}},
    });
    let hello = app
        .post("/mcp")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .body(hello.to_string())
        .await;
    hello
        .assert_ok()
        .assert_header("Cache-Control", "no-store")
        .assert_header_missing("Set-Cookie")
        .assert_header_missing("Mcp-Session-Id");
    let hello = &hello.json()["result"];
    assert_eq!(hello["protocolVersion"], "2025-06-18");
    assert_eq!(hello["serverInfo"]["name"], "linceu-parlamentar");
    assert_eq!(hello["serverInfo"]["title"], "Linceu Parlamentar");
    let instructions = hello["instructions"].as_str().unwrap();
    for rule in [
        "sem estimar",
        "O que não vier destas ferramentas não é do Linceu Parlamentar",
        "avise que o Linceu Parlamentar não conferiu",
        "Não some nem compare números de fora com os números daqui",
        "não cite nomes",
    ] {
        assert!(instructions.contains(rule), "missing from the instructions: {rule}");
    }

    let notice = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    request(&app, notice).await.assert_status(202);
    let answer = call(&app, "ranking", &json!({"de": "2023-05", "ate": "2023-06"})).await;
    let result = &answer.json()["result"];
    assert_eq!(result["isError"], false);
    let first = &result["structuredContent"]["resposta"]["deputados"][0];
    assert_eq!(
        (&first["nome"], &first["total"]["centavos"]),
        (&json!("Bruno Quimera"), &json!(30000))
    );
    // Clients that only read text get the same.
    let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap())?;
    assert_eq!(text, result["structuredContent"]);

    Ok(())
}

#[laravel::test]
async fn a_client_of_the_newest_version_asks_without_a_handshake(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    let message = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {
            "name": "total_geral", "arguments": {"periodo": "2023"},
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {"name": "teste", "version": "1"},
                "io.modelcontextprotocol/clientCapabilities": {},
            },
        },
    });
    let answer = app
        .post("/mcp")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", "2026-07-28")
        .header("Mcp-Method", "tools/call")
        .header("Mcp-Name", "total_geral")
        .body(message.to_string())
        .await;
    assert_eq!(
        answer.assert_ok().json()["result"]["structuredContent"]["resposta"]["total"],
        json!({"texto": "R$ 400,00", "centavos": 40000})
    );

    Ok(())
}

#[laravel::test]
async fn every_tool_only_reads_and_answers_what_its_schema_says(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    let list = request(&app, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).await;
    let tools = list.json()["result"]["tools"].as_array().unwrap().clone();
    let questions = questions(ANA, BRUNO, COMPANY);
    assert_eq!(
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        questions.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );

    for (tool, (name, arguments)) in tools.iter().zip(&questions) {
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{name}");
        assert!(tool["description"].as_str().unwrap().contains("ão "), "{name}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{name}");
        for (field, about) in tool["inputSchema"]["properties"].as_object().unwrap() {
            assert!(about["description"].is_string(), "{name}.{field}");
        }

        let answer = call(&app, name, arguments).await;
        let answer = &answer.json()["result"];
        assert_eq!(answer["isError"], false, "{name}: {answer}");
        let content = answer["structuredContent"].as_object().unwrap();
        for field in tool["outputSchema"]["required"].as_array().unwrap() {
            assert!(content.contains_key(field.as_str().unwrap()), "{name}.{field}");
        }
        let text = answer["content"][0]["text"].as_str().unwrap();
        let mut proofs = 0;
        for address in text.split("\"http://localhost").skip(1) {
            app.get(address.split('"').next().unwrap()).await.assert_ok();
            proofs += 1;
        }
        assert!(proofs > 0, "{name}");
    }

    Ok(())
}

#[laravel::test]
async fn what_a_tool_does_not_understand_comes_back_explained(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;

    for (tool, arguments, reason) in [
        ("ranking", json!({"periodo": "1999"}), "Use um destes anos"),
        (
            "ranking",
            json!({"ano": "2023"}),
            "Entrada inválida: há um campo que não existe. Os campos são `periodo`",
        ),
        ("uso_do_deputado", json!({}), "Entrada inválida: falta o campo `id`"),
        (
            "uso_do_deputado",
            json!({"id": "Ana"}),
            "Entrada inválida: há um campo com o tipo errado. O certo é um número inteiro",
        ),
        (
            "uso_do_deputado",
            json!({"id": 99_999_999_999_u64}),
            "Entrada inválida: há um número fora do limite",
        ),
    ] {
        let answer = call(&app, tool, &arguments).await;
        let result = &answer.assert_ok().json()["result"];

        assert_eq!(result["isError"], true, "{tool} {arguments}");
        assert!(
            result["content"][0]["text"].as_str().unwrap().contains(reason),
            "{result}"
        );
    }
    let answer = call(&app, "apagar_tudo", &json!({})).await.json();
    assert!(
        answer["error"]["message"]
            .as_str()
            .unwrap()
            .contains("buscar_deputados, ranking")
    );

    Ok(())
}

#[laravel::test]
async fn only_the_site_itself_is_accepted_as_an_origin(app: Application) {
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

    request(&app, list)
        .header("Origin", "http://localhost")
        .await
        .assert_ok();
    for (header, value) in [
        ("Origin", "http://evil.example"),
        ("Origin", "https://localhost.evil.example"),
        ("Origin", "null"),
        ("Host", "evil.example"),
        ("Host", "localhost.evil.example"),
    ] {
        request(&app, list).header(header, value).await.assert_status(403);
    }
    // A forged host in another header changes nothing.
    request(&app, list)
        .header("X-Forwarded-Host", "evil.example")
        .await
        .assert_ok()
        .assert_dont_see("evil.example");
}

#[laravel::test]
async fn what_is_not_a_message_is_refused(app: Application) {
    for body in [
        "",
        "{",
        "[]",
        "null",
        "{\"jsonrpc\":\"2.0\"}",
        "\0",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"x\"}",
    ] {
        let answer = request(&app, body).await;
        let status = answer.status().as_u16();

        assert!((200..500).contains(&status), "{status} of {body:?}");
        answer.assert_dont_see("panicked").assert_dont_see("src/");
    }
    let deep = format!("{}{}", "[".repeat(30_000), "]".repeat(30_000));
    assert!(request(&app, deep).await.status().is_client_error());
    request(&app, " ".repeat(65 * 1024)).await.assert_status(413);
    app.get("/mcp").await.assert_status(405).assert_header("Allow", "POST");
    app.delete("/mcp").await.assert_status(405);
}

#[laravel::test(app = without_server)]
async fn the_server_can_be_turned_off(app: Application) {
    request(&app, "{}").await.assert_not_found();
    app.get("/mcp").await.assert_not_found();
}

#[laravel::test]
async fn without_data_every_tool_explains_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    for (tool, arguments) in &questions(ANA, BRUNO, COMPANY)[..8] {
        let answer = call(&app, tool, arguments).await;
        let result = &answer.assert_ok().json()["result"];

        assert_eq!(result["isError"], true, "{tool}: {result}");
    }

    Ok(())
}

/// The site counts the ties for its own questions, and that is not part of what other AIs get.
#[laravel::test]
async fn the_ranking_has_nothing_that_only_the_site_uses(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_two(&app).await;
    let expected = [
        "medida",
        "sentido",
        "despesa",
        "deputados_comparados",
        "deputados_na_selecao",
        "deputados",
        "total_de_todos_os_deputados",
    ];

    let answer = call(&app, "ranking", &json!({})).await.json();
    let answer = answer["result"]["structuredContent"]["resposta"].as_object().unwrap();
    assert!(answer.keys().eq(expected), "{answer:?}");

    let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let tools = request(&app, message.to_string()).await.json();
    let ranking = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "ranking")
        .unwrap();
    let schema = ranking["outputSchema"]["$defs"]["Ranked"]["properties"]
        .as_object()
        .unwrap();
    assert!(schema.keys().eq(expected), "{schema:?}");

    Ok(())
}
