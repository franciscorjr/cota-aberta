//! The MCP server, through which other AIs ask the questions of [`super::questions`]. It has no
//! sessions, so each request stands alone.

mod tools;

use std::sync::Arc;
use std::time::Duration;

use laravel::axum::body::Body;
use laravel::prelude::*;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use super::questions::Problem;
use super::site::sharing::Site;
use crate::config::mcp::Mcp;

pub const MAX_BODY_BYTES: usize = 64 * 1024;
/// How long a question may take. The database may be waking up.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

/// `{site}` is the name of the site.
const INSTRUCTIONS: &str = "Dados oficiais da Câmara sobre a cota parlamentar (CEAP) dos deputados federais, desde fevereiro de 2023. Responda só com os números das ferramentas, sem estimar nem completar o que faltar. Diga o período da resposta, repasse os avisos que ela traz e inclua o link de comprovação. Para falar de uma pessoa, descubra antes o identificador com buscar_deputados. Se houver mais de uma pessoa possível, pergunte qual é. O site não avalia mandatos nem diz se uma despesa é irregular. Não há dados de salário, verba de gabinete, emendas nem votações. O que não vier destas ferramentas não é do {site}. Se a pessoa quiser dados de outra fonte, responda em separado, diga qual é a fonte e avise que o {site} não conferiu. Não some nem compare números de fora com os números daqui. Se perguntarem quem é corrupto ou desonesto, diga que estes dados não respondem a isso e não cite nomes.";
const TOO_SLOW: &str =
    "A consulta demorou demais, talvez porque o banco de dados estava parado. Tente de novo em alguns segundos.";
const FAILED: &str = "Não foi possível responder agora. Tente de novo em alguns instantes.";

/// A question on its way to the task of the request, and where its answer goes.
struct Call {
    tool: String,
    arguments: JsonObject,
    answer: oneshot::Sender<Result<Value, String>>,
}

/// The library runs each tool in a task of its own, which has no access to the database or the cache of
/// the request. So the tools only send the questions, and the task of the request answers them.
#[derive(Clone)]
struct Server {
    site: Arc<Site>,
    calls: mpsc::Sender<Call>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new(self.site.slug(), env!("CARGO_PKG_VERSION")).with_title(&self.site.name),
            )
            .with_instructions(INSTRUCTIONS.replace("{site}", &self.site.name))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools::all()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if !tools::exists(&request.name) {
            return Err(ErrorData::invalid_params(
                format!(
                    "Ferramenta desconhecida. As que existem são: {}.",
                    tools::names().join(", ")
                ),
                None,
            ));
        }

        let failed = || ErrorData::internal_error(FAILED, None);
        let (answer, answered) = oneshot::channel();
        let call = Call {
            tool: request.name.into_owned(),
            arguments: request.arguments.unwrap_or_default(),
            answer,
        };
        self.calls.send(call).await.map_err(|_| failed())?;
        let result = match answered.await.map_err(|_| failed())? {
            Ok(answer) => CallToolResult::structured(answer),
            // An error of the tool, instead of the protocol, reaches whoever asked...
            Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
        };

        Ok(CallToolResponse::Complete(result))
    }
}

pub async fn answer(request: Request) -> Response {
    let (sender, mut calls) = mpsc::channel::<Call>(1);
    let site = Arc::new(Site::current());
    let config = config(&site);
    let server = Server { site, calls: sender };
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    let answer_calls = async {
        while let Some(call) = calls.recv().await {
            // Whoever asked may be gone...
            let _ = call.answer.send(ask(tools::call(&call.tool, call.arguments)).await);
        }
        std::future::pending::<()>().await;
    };

    let response = laravel::task::select! {
        response = service.handle(request.into_http()) => response,
        () = answer_calls => unreachable!("the calls never end by themselves"),
    };

    Response::from_http(response.map(Body::new))
}

/// The answer, or the text that explains why there is none.
async fn ask(answer: impl Future<Output = Result<Value, Problem>>) -> Result<Value, String> {
    match tokio::time::timeout(LONGEST_ANSWER, answer).await {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(Problem::Question(text))) => Err(text),
        Ok(Err(Problem::Internal(error))) => {
            laravel::report(error);
            Err(FAILED.into())
        }
        Err(_) => Err(TOO_SLOW.into()),
    }
}

/// Only the address of the site is accepted, so that no page of another one reaches the server through
/// a visitor's browser. Programs that aren't browsers send no origin.
fn config(site: &Site) -> StreamableHttpServerConfig {
    let settings = laravel::config();
    let other_hosts = settings.section::<Mcp>().other_hosts.iter();
    StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(MAX_BODY_BYTES)
        .with_allowed_hosts(other_hosts.chain([site.host()]))
        .with_allowed_origins([site.absolute("")])
        .enforce_origin_validation()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_question_that_takes_too_long_asks_to_try_again() {
        assert_eq!(ask(std::future::pending()).await, Err(TOO_SLOW.into()));
    }
}
