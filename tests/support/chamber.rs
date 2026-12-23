//! Builds files in the Chamber's format, with invented data only.
#![allow(dead_code)]

use std::io::{Cursor, Write};

use laravel::http::client::{self, HttpFake};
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

/// Serves these files as the Chamber would. Dropping the fake stops it.
pub fn serve(files: &[(i32, &[Row])]) -> HttpFake {
    files.iter().fold(client::fake(), |http, (year, rows)| {
        http.with(&url(*year), client::response().body(zip(&csv(rows))))
    })
}
