//! Reads the only resources of the Chamber the site needs. A deputy's own page must never
//! be requested, because it brings the CPF and the date of birth.

use cota_core::privacy::mask_valid_cpfs;
use laravel::http::client::{self, Backoff, Error};
use laravel::prelude::*;
use laravel::time::civil::{self, DateTime};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use super::content::{Event, ListedDeputy};
use super::errors::{RegistryError, is_transient_status};

const API_URL: &str = "https://dadosabertos.camara.leg.br/api/v2";
const FILES_URL: &str = "https://dadosabertos.camara.leg.br/arquivos";
const LEADERS_PER_PAGE: usize = 100;
const USER_AGENT: &str = "LinceuParlamentar (+https://github.com/franciscorjr/cota-aberta)";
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
    #[serde(default)]
    href: String,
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

/// Everyone who appears in a legislature, which may be no one yet. A deputy has a row for each party.
pub async fn deputies(legislature: i32) -> Result<Vec<ListedDeputy>, RegistryError> {
    let what = format!("the list of legislature {legislature}");
    let mut deputies = Vec::new();

    for page in 1.. {
        let url = format!("{API_URL}/deputados?idLegislatura={legislature}&ordem=ASC&ordenarPor=nome&pagina={page}");
        let answer: Answer<DeputyRow> = get(&url, &what).await?;
        let has_next = answer.links.iter().any(|link| link.rel == "next");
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

/// The first and the last day of a role.
pub type Days = (civil::Date, Option<civil::Date>);

/// A leadership of a party, a bloc or another group.
pub struct Leader {
    pub deputy_id: i32,
    pub title: String,
    pub group_type: String,
    pub group: String,
    pub days: Days,
}

/// A member of the board or of a committee.
pub struct Member {
    pub deputy_id: i32,
    pub title: String,
    pub days: Days,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeaderRow {
    parlamentar: Person,
    titulo: String,
    bancada: Group,
    data_inicio: civil::Date,
    #[serde(default, deserialize_with = "optional_date")]
    data_fim: Option<civil::Date>,
}

#[derive(Deserialize)]
struct Person {
    id: i32,
}

#[derive(Deserialize)]
struct Group {
    tipo: Option<String>,
    nome: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BoardRow {
    id: i32,
    titulo: String,
    data_inicio: civil::Date,
    #[serde(default, deserialize_with = "optional_date")]
    data_fim: Option<civil::Date>,
}

#[derive(Deserialize)]
struct CommitteeRow {
    id: i32,
    nome: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitteeMemberRow {
    uri_orgao: String,
    uri_deputado: String,
    cargo: String,
    data_inicio: civil::Date,
    #[serde(default, deserialize_with = "optional_date")]
    data_fim: Option<civil::Date>,
}

/// A page of the leaders of a legislature, and how many pages there are.
pub async fn leaders(legislature: i32, page: usize) -> Result<(Vec<Leader>, usize), RegistryError> {
    let what = format!("the leaders of legislature {legislature}");
    let url = format!("{API_URL}/legislaturas/{legislature}/lideres?itens={LEADERS_PER_PAGE}&pagina={page}");
    let answer: Answer<LeaderRow> = get(&url, &what).await?;
    let pages = answer
        .links
        .iter()
        .find(|link| link.rel == "last")
        .map_or(Some(page), |link| page_of(&link.href))
        .ok_or(RegistryError::Unreadable { what })?;

    let leaders = answer
        .dados
        .into_iter()
        .map(|row| Leader {
            deputy_id: row.parlamentar.id,
            title: clean_text(&row.titulo),
            group_type: clean_text(&row.bancada.tipo.unwrap_or_default()),
            group: clean_text(&row.bancada.nome.unwrap_or_default()),
            days: (row.data_inicio, row.data_fim),
        })
        .collect();

    Ok((leaders, pages))
}

/// The Chamber's board in a legislature.
pub async fn board(legislature: i32) -> Result<Vec<Member>, RegistryError> {
    let url = format!("{API_URL}/legislaturas/{legislature}/mesa");
    let rows: Vec<BoardRow> = single_page(&url, &format!("the board of legislature {legislature}")).await?;

    Ok(rows
        .into_iter()
        .map(|row| Member {
            deputy_id: row.id,
            title: clean_text(&row.titulo),
            days: (row.data_inicio, row.data_fim),
        })
        .collect())
}

/// The identifiers and names of today's permanent committees.
pub async fn permanent_committees() -> Result<Vec<(i32, String)>, RegistryError> {
    let url = format!("{API_URL}/orgaos?codTipoOrgao=2&itens=100");
    let rows: Vec<CommitteeRow> = single_page(&url, "the list of permanent committees").await?;

    Ok(rows.into_iter().map(|row| (row.id, clean_text(&row.nome))).collect())
}

/// Everyone in the file of committees of a legislature, with the committee's identifier.
pub async fn committee_members(legislature: i32) -> Result<Vec<(i32, Member)>, RegistryError> {
    let what = format!("the committee members of legislature {legislature}");
    let url = format!("{FILES_URL}/orgaosDeputados/json/orgaosDeputados-L{legislature}.json");
    let answer: Answer<CommitteeMemberRow> = get(&url, &what).await?;

    answer
        .dados
        .into_iter()
        .map(|row| {
            let member = Member {
                deputy_id: id_of(&row.uri_deputado)?,
                title: clean_text(&row.cargo),
                days: (row.data_inicio, row.data_fim),
            };

            Some((id_of(&row.uri_orgao)?, member))
        })
        .collect::<Option<_>>()
        .ok_or(RegistryError::Unreadable { what })
}

/// For a resource that must fit in a page. More of them would be left out without notice.
async fn single_page<T: DeserializeOwned>(url: &str, what: &str) -> Result<Vec<T>, RegistryError> {
    let answer: Answer<T> = get(url, what).await?;
    if answer.links.iter().any(|link| link.rel == "next") {
        return Err(RegistryError::Incomplete(format!("{what} has more than one page")));
    }

    Ok(answer.dados)
}

/// The identifier at the end of a resource's address.
fn id_of(uri: &str) -> Option<i32> {
    uri.rsplit('/').next()?.parse().ok()
}

fn page_of(url: &str) -> Option<usize> {
    url.split(['?', '&'])
        .find_map(|parameter| parameter.strip_prefix("pagina="))?
        .parse()
        .ok()
}

/// The file has an empty text where the API has none.
fn optional_date<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<civil::Date>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .filter(|text| !text.is_empty())
        .map(|text| text.parse().map_err(serde::de::Error::custom))
        .transpose()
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
    text.map(|text| clean_text(&text))
}

fn clean_text(text: &str) -> String {
    mask_valid_cpfs(text.trim())
}
