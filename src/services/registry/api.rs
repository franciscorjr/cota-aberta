//! Reads the only two resources of the Chamber's API the site needs. A deputy's own page must never
//! be requested, because it brings the CPF and the date of birth.

use cota_core::privacy::mask_valid_cpfs;
use laravel::http::client::{self, Backoff, Error};
use laravel::prelude::*;
use laravel::time::civil::DateTime;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::content::{Event, ListedDeputy};
use super::errors::{RegistryError, is_transient_status};

const API_URL: &str = "https://dadosabertos.camara.leg.br/api/v2";
const USER_AGENT: &str = "CotaAberta (+https://github.com/franciscorjr/cota-aberta)";
const ATTEMPTS: u32 = 4;

/// Unknown fields, such as the e-mail, are dropped here.
#[derive(Deserialize)]
struct Answer<T> {
    dados: Vec<T>,
    #[serde(default)]
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    rel: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeputyRow {
    id: i32,
    nome: Option<String>,
    sigla_uf: Option<String>,
    url_foto: Option<String>,
    id_legislatura: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventRow {
    data_hora: DateTime,
    situacao: Option<String>,
    condicao_eleitoral: Option<String>,
    descricao_status: Option<String>,
    nome_eleitoral: Option<String>,
    sigla_partido: String,
    sigla_uf: Option<String>,
    id_legislatura: i32,
}

/// Everyone who appears in a legislature. A deputy has a row for each party.
pub async fn deputies(legislature: i32) -> Result<Vec<ListedDeputy>, RegistryError> {
    let what = format!("the list of legislature {legislature}");
    let mut deputies = Vec::new();

    for page in 1.. {
        let url = format!("{API_URL}/deputados?idLegislatura={legislature}&ordem=ASC&ordenarPor=nome&pagina={page}");
        let answer: Answer<DeputyRow> = get(&url, &what).await?;
        let has_next = answer.links.iter().any(|link| link.rel == "next");
        if answer.dados.is_empty() && page == 1 {
            return Err(RegistryError::Incomplete(format!("{what} is empty")));
        }
        deputies.extend(answer.dados.into_iter().map(|row| ListedDeputy {
            id: row.id,
            legislature: row.id_legislatura,
            name: clean(row.nome),
            state: row.sigla_uf,
            photo_url: row.url_foto,
        }));
        if !has_next {
            break;
        }
    }

    Ok(deputies)
}

/// Every event in the history of a deputy, of all legislatures.
pub async fn history(deputy_id: i32) -> Result<Vec<Event>, RegistryError> {
    let url = format!("{API_URL}/deputados/{deputy_id}/historico");
    let answer: Answer<EventRow> = get(&url, &format!("the history of deputy {deputy_id}")).await?;

    Ok(answer
        .dados
        .into_iter()
        .map(|row| Event {
            legislature: row.id_legislatura,
            occurred_at: row.data_hora,
            situation: clean(row.situacao),
            condition: clean(row.condicao_eleitoral),
            description: clean(row.descricao_status),
            name: clean(row.nome_eleitoral),
            party: row.sigla_partido,
            state: row.sigla_uf,
        })
        .collect())
}

/// The client waits as long as `Retry-After` asks for, if that fits in the total time.
async fn get<T: DeserializeOwned>(url: &str, what: &str) -> Result<Answer<T>, RegistryError> {
    let response = client::get(url)
        .accept_json()
        .header("user-agent", USER_AGENT)
        .timeout(15.seconds())
        .retry(ATTEMPTS, Backoff::exponential(500.milliseconds()))
        .retry_when(|error, _| match error {
            Error::Connection(_) => true,
            Error::Status(response) => is_transient_status(response.status().as_u16()),
            _ => false,
        })
        .total_timeout(40.seconds())
        .ensure_successful()
        .await
        .map_err(|error| RegistryError::request(what, &error))?;

    response.json().map_err(|error| RegistryError::request(what, &error))
}

/// Nothing the Chamber sends as free text is stored with a CPF in it.
fn clean(text: Option<String>) -> Option<String> {
    text.map(|text| mask_valid_cpfs(text.trim()))
}
