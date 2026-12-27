use laravel::head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Deserialize;

use crate::services::ask::asking::{Asked, ask};
use crate::services::ask::examples;
use crate::services::ask::interpretation::Interpretation;
use crate::services::ask::question::MAX_CHARACTERS;
use crate::services::ask::reply::Reply;
use crate::services::site::sharing::page_head;
use crate::services::site::version;

/// The most bytes of a question, with what goes along with it.
pub const MAX_BODY_BYTES: usize = 4 * 1024;
/// How long a conversation is. It only limits the page: the costs have limits of their own.
const MAX_QUESTIONS: usize = 15;
const URL: &str = "/perguntar";

/// What the page sends.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    pergunta: Option<String>,
    interpretacao: Option<Interpretation>,
    anterior: Option<Interpretation>,
}

/// What a browser without JavaScript sends: a question, or the number of an example.
#[laravel::input]
pub struct Form {
    pergunta: Option<String>,
    exemplo: Option<usize>,
}

pub async fn show() -> laravel::Result<Page> {
    page(None).await
}

pub async fn store(request: Request) -> laravel::Result<Response> {
    let network = request.ip_network().to_string();
    let kind = request.header("Content-Type").unwrap_or_default().to_owned();

    if kind.starts_with("application/json") {
        // Its errors could quote the question, so nobody sees them...
        let body = request.content().ok_or_else(|| laravel::abort(422))?;
        let sent: Sent = serde_json::from_slice(body).map_err(|_| laravel::abort(422))?;
        let asked = match (sent.pergunta, sent.interpretacao) {
            (Some(question), None) => Asked::Written(question),
            (None, Some(interpretation)) => Asked::Ready(interpretation),
            _ => return Err(laravel::abort(422)),
        };

        return Ok(Json(ask(asked, sent.anterior, &network).await).into_response());
    }
    laravel::abort_unless(kind.starts_with("application/x-www-form-urlencoded"), 415)?;

    let form: Form = request.parse().map_err(|_| laravel::abort(422))?;
    let example = match form.exemplo {
        Some(number) => {
            let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;

            examples(&version.timeline()).into_iter().nth(number)
        }
        None => None,
    };
    let asked = match example {
        Some(example) => Asked::Ready(example.interpretation),
        None => Asked::Written(form.pergunta.unwrap_or_default()),
    };
    let reply = ask(asked, None, &network).await;

    Ok(page(Some(reply.alone())).await?.into_response())
}

/// The conversation is only in the memory of the page. With a reply, it is the one of a form.
async fn page(reply: Option<Reply>) -> laravel::Result<Page> {
    let version = version::current().await?.ok_or_else(|| laravel::abort(503))?;
    head::merge(
        page_head(
            "Pergunte sobre a cota",
            "Pergunte sobre o uso da cota parlamentar com as suas palavras. Os números são os dados oficiais da Câmara.",
            URL,
        )
        .await?,
    );

    Ok(inertia::render(
        "Ask",
        props! {
            examples => examples(&version.timeline()),
            maxCharacters => MAX_CHARACTERS,
            maxQuestions => MAX_QUESTIONS,
            reply => reply,
            // For what the page finds out by itself...
            unsent => Reply::unsent(),
            unavailable => Reply::unavailable(),
        },
    ))
}
