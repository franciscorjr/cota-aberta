//! Builds files in the Chamber's format, with invented data only.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use laravel::http::client::{self, FakeResponse, HttpFake, Request};
use serde_json::{Value, json};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Invented, but with valid check digits, so that a leak can be searched for.
pub const DEPUTY_CPF: &str = "11144477735";
pub const SUPPLIER_CPF: &str = "12345678909";
pub const PASSENGER: &str = "PASSAGEIRO INVENTADO";
pub const CARD: &str = "CARTEIRA-INVENTADA";

const COLUMNS: [(&str, &str); 32] = [
    ("txNomeParlamentar", "Deputada Inventada"),
    ("cpf", DEPUTY_CPF),
    ("ideCadastro", "900001"),
    ("nuCarteiraParlamentar", CARD),
    ("nuLegislatura", "2023"),
    ("sgUF", "SP"),
    ("sgPartido", "INV"),
    ("codLegislatura", "57"),
    ("numSubCota", "3"),
    ("txtDescricao", "CATEGORIA INVENTADA"),
    ("numEspecificacaoSubCota", "1"),
    ("txtDescricaoEspecificacao", ""),
    ("txtFornecedor", "FORNECEDOR INVENTADO LTDA"),
    ("txtCNPJCPF", "123.456.780/0019-5"),
    ("txtNumero", "NF-1"),
    ("indTipoDocumento", "0"),
    ("datEmissao", "2025-03-04T00:00:00"),
    ("vlrDocumento", "100.5"),
    ("vlrGlosa", "0.0"),
    ("vlrLiquido", "100.5"),
    ("numMes", "3"),
    ("numAno", "2025"),
    ("numParcela", "0"),
    ("txtPassageiro", PASSENGER),
    ("txtTrecho", ""),
    ("numLote", "1"),
    ("numRessarcimento", "0"),
    ("datPagamentoRestituicao", ""),
    ("vlrRestituicao", ""),
    ("nuDeputadoId", "1"),
    ("ideDocumento", "7000001"),
    ("urlDocumento", "https://example.com/documento.pdf"),
];

pub type Row = Vec<(&'static str, String)>;

/// A row with the given columns changed.
pub fn row(changes: &[(&'static str, &str)]) -> Row {
    let mut row: Row = COLUMNS
        .iter()
        .map(|(column, value)| (*column, (*value).to_owned()))
        .collect();
    for (column, value) in changes {
        row.iter_mut().find(|(name, _)| name == column).unwrap().1 = (*value).to_owned();
    }

    row
}

/// The given number of rows, each of R$ 100.50.
pub fn rows(year: i32, count: usize) -> Vec<Row> {
    vec![row(&[("numAno", &year.to_string())]); count]
}

pub fn header() -> String {
    line(COLUMNS.iter().map(|(column, _)| *column))
}

pub fn csv(rows: &[Row]) -> String {
    let mut csv = format!("\u{feff}{}", header());
    for row in rows {
        csv += &line(row.iter().map(|(_, value)| value.as_str()));
    }

    csv
}

fn line<'a>(values: impl Iterator<Item = &'a str>) -> String {
    let values: Vec<_> = values
        .map(|value| format!("\"{}\"", value.replace('"', "\"\"")))
        .collect();

    values.join(";") + "\r\n"
}

pub fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }

    zip.finish().unwrap().into_inner()
}

pub fn zip(csv: &str) -> Vec<u8> {
    zip_of(&[("Ano.csv", csv.as_bytes())])
}

pub fn url(year: i32) -> String {
    format!("https://www.camara.leg.br/cotas/Ano-{year}.csv.zip")
}

pub fn file(rows: &[Row]) -> FakeResponse {
    client::response().body(zip(&csv(rows)))
}

/// Serves these files, and a registry of 513 deputies, as the Chamber would. Dropping the fake
/// stops it.
pub fn serve(files: &[(i32, &[Row])]) -> HttpFake {
    serve_with(files, &Registry::default())
}

pub fn serve_with(files: &[(i32, &[Row])], registry: &Registry) -> HttpFake {
    let http = files
        .iter()
        .fold(client::fake(), |http, (year, rows)| http.with(&url(*year), file(rows)));

    registry.serve(http)
}

const API: &str = "https://dadosabertos.camara.leg.br/api/v2/deputados";
/// The person of the default expense row.
pub const FIRST_DEPUTY: i32 = 900_001;
pub const EMAIL: &str = "inventada@example.com";
pub const BIRTH: &str = "1970-12-31";

/// Invented deputies, with their rows in the Chamber's list and their events.
#[derive(Clone)]
pub struct Registry(pub BTreeMap<i32, Deputy>);

#[derive(Clone)]
pub struct Deputy {
    pub listed: Vec<Value>,
    pub events: Vec<Value>,
}

impl Default for Registry {
    /// Every deputy enters on the first day and never leaves.
    fn default() -> Self {
        Self::of(513)
    }
}

impl Registry {
    pub fn of(deputies: i32) -> Self {
        let ids = FIRST_DEPUTY..FIRST_DEPUTY + deputies;

        Self(ids.map(|id| (id, Deputy::new(id))).collect())
    }

    pub fn deputy(&mut self, id: i32) -> &mut Deputy {
        self.0.get_mut(&id).unwrap()
    }

    /// Replaces the events of the first deputy.
    pub fn with_events(mut self, events: &[(&str, &str)]) -> Self {
        self.deputy(FIRST_DEPUTY).events = events.iter().map(|(time, situation)| event(time, situation)).collect();

        self
    }

    pub fn serve(&self, http: HttpFake) -> HttpFake {
        let registry = self.0.clone();

        http.with(&format!("{API}*"), move |request: &Request| {
            let path = request.url().strip_prefix(API).unwrap();
            if let Some(query) = path.strip_prefix("?idLegislatura=") {
                assert!(query.ends_with("&pagina=1"));
                let legislature: i32 = query.split('&').next().unwrap().parse().unwrap();
                let rows: Vec<_> = registry
                    .values()
                    .flat_map(|deputy| deputy.listed.clone())
                    .filter(|row| row["idLegislatura"] == legislature)
                    .collect();

                return client::response().json(json!({ "dados": rows, "links": [{ "rel": "self", "href": "" }] }));
            }

            // Anything else, such as a deputy's own page, doesn't exist here...
            path.strip_prefix('/')
                .and_then(|path| path.strip_suffix("/historico"))
                .and_then(|id| registry.get(&id.parse().ok()?))
                .map_or(client::response().status(404), |deputy| {
                    client::response().json(json!({ "dados": deputy.events, "links": [] }))
                })
        })
    }
}

impl Deputy {
    pub fn new(id: i32) -> Self {
        Self {
            listed: vec![listed(id, &[])],
            events: vec![event("2023-02-01T12:00", "Exercício")],
        }
    }
}

/// A row of the list, with the personal data the Chamber sends.
pub fn listed(id: i32, changes: &[(&str, Value)]) -> Value {
    let mut row = json!({
        "id": id,
        "uri": format!("{API}/{id}"),
        "nome": "Deputada Inventada",
        "siglaPartido": "INV",
        "siglaUf": "SP",
        "idLegislatura": 57,
        "urlFoto": format!("https://example.com/{id}.jpg"),
        "email": EMAIL,
        "cpf": DEPUTY_CPF,
        "dataNascimento": BIRTH,
    });
    for (field, value) in changes {
        row[*field] = value.clone();
    }

    row
}

pub fn event(time: &str, situation: &str) -> Value {
    event_with(time, situation, &[])
}

pub fn event_with(time: &str, situation: &str, changes: &[(&str, Value)]) -> Value {
    let mut event = json!({
        "id": 1,
        "nome": "FULANA INVENTADA DA SILVA",
        "nomeEleitoral": "DEPUTADA INVENTADA",
        "siglaPartido": "INV",
        "siglaUf": "SP",
        "idLegislatura": 57,
        "dataHora": time,
        "situacao": situation,
        "condicaoEleitoral": "Titular",
        "descricaoStatus": "Evento inventado",
        "email": EMAIL,
        "dataNascimento": BIRTH,
    });
    for (field, value) in changes {
        event[*field] = value.clone();
    }

    event
}
