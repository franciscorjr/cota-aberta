use std::io::{self, Cursor, Read};
use std::str::FromStr;

use cota_core::{money, privacy, usage};
use csv::{ErrorKind, StringRecord};
use laravel::time::civil::DateTime;
use sha2::{Digest, Sha256};
use zip::ZipArchive;
use zip::read::ZipFile;

use super::errors::{Rejection, Rule};
use crate::support::hex;

/// Rows sent to the database in each `INSERT`. PostgreSQL accepts 65,535 parameters per command,
/// which is 2,621 rows.
pub const BLOCK_ROWS: usize = 1_000;
pub const MAX_CSV_BYTES: u64 = 300 * 1024 * 1024;

const COLUMNS: [&str; 32] = [
    "txNomeParlamentar",
    "cpf",
    "ideCadastro",
    "nuCarteiraParlamentar",
    "nuLegislatura",
    "sgUF",
    "sgPartido",
    "codLegislatura",
    "numSubCota",
    "txtDescricao",
    "numEspecificacaoSubCota",
    "txtDescricaoEspecificacao",
    "txtFornecedor",
    "txtCNPJCPF",
    "txtNumero",
    "indTipoDocumento",
    "datEmissao",
    "vlrDocumento",
    "vlrGlosa",
    "vlrLiquido",
    "numMes",
    "numAno",
    "numParcela",
    "txtPassageiro",
    "txtTrecho",
    "numLote",
    "numRessarcimento",
    "datPagamentoRestituicao",
    "vlrRestituicao",
    "nuDeputadoId",
    "ideDocumento",
    "urlDocumento",
];

/// The positions in [`COLUMNS`] of the columns that are stored. The deputy's CPF, the
/// parliamentary card and the passenger are never read.
mod column {
    pub const HOLDER_NAME: usize = 0;
    pub const DEPUTY_ID: usize = 2;
    pub const STATE: usize = 5;
    pub const PARTY: usize = 6;
    pub const CATEGORY_CODE: usize = 8;
    pub const CATEGORY_NAME: usize = 9;
    pub const SUBCATEGORY_CODE: usize = 10;
    pub const SUBCATEGORY_NAME: usize = 11;
    pub const SUPPLIER_NAME: usize = 12;
    pub const SUPPLIER_DOCUMENT: usize = 13;
    pub const DOCUMENT_NUMBER: usize = 14;
    pub const DOCUMENT_TYPE: usize = 15;
    pub const ISSUED_AT: usize = 16;
    pub const DOCUMENT_VALUE: usize = 17;
    pub const REJECTED_VALUE: usize = 18;
    pub const NET_VALUE: usize = 19;
    pub const MONTH: usize = 20;
    pub const YEAR: usize = 21;
    pub const ROUTE: usize = 24;
    pub const REFUNDED_VALUE: usize = 28;
    pub const SOURCE_DOCUMENT_ID: usize = 30;
    pub const SOURCE_URL: usize = 31;
}

/// An entry of the file, already masked.
pub struct Expense {
    pub row_number: i32,
    pub deputy_id: Option<i32>,
    pub holder_name: String,
    pub state: String,
    pub party: String,
    pub year: i16,
    pub month: i16,
    pub category_code: i32,
    pub category_name: String,
    pub subcategory_code: i32,
    pub subcategory_name: String,
    pub supplier_name: String,
    pub supplier_document: String,
    pub document_number: String,
    pub document_type: i16,
    pub issued_at: Option<DateTime>,
    pub document_cents: i64,
    pub rejected_cents: Option<i64>,
    pub net_cents: i64,
    pub refunded_cents: Option<i64>,
    pub used_cents: i64,
    pub route: String,
    pub source_document_id: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct FileDigest {
    pub bytes: u64,
    pub sha256: String,
}

/// Hashes the only CSV of a ZIP without holding it in memory.
pub fn digest_csv(zip: &[u8], max_bytes: u64) -> Result<FileDigest, Rejection> {
    let mut archive = open_zip(zip)?;
    let mut csv = only_csv(&mut archive)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0;

    loop {
        let read = csv.read(&mut buffer).map_err(|error| unreadable_zip(&error))?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        if bytes > max_bytes {
            return Err(Rejection::new(
                Rule::CsvTooLarge,
                format!("the CSV is larger than {max_bytes} bytes"),
            ));
        }
        hasher.update(&buffer[..read]);
    }

    Ok(FileDigest {
        bytes,
        sha256: hex(&hasher.finalize()),
    })
}

/// Reads the CSV of a year in blocks and returns how many rows it holds. `send` returns whether to
/// go on, so that reading stops when nobody is storing the rows any more.
pub fn read_expenses(zip: &[u8], year: i32, mut send: impl FnMut(Vec<Expense>) -> bool) -> Result<i32, Rejection> {
    let mut archive = open_zip(zip)?;
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(only_csv(&mut archive)?);

    let header = reader.headers().map_err(|error| unreadable_row(&error))?;
    if !header.iter().eq(COLUMNS) {
        return Err(Rejection::new(
            Rule::Columns,
            "the columns are not the 32 known ones, in order",
        ));
    }

    let mut record = StringRecord::new();
    let mut block = Vec::with_capacity(BLOCK_ROWS);
    let mut rows = 0;

    while reader
        .read_record(&mut record)
        .map_err(|error| unreadable_row(&error))?
    {
        rows += 1;
        block.push(
            Row {
                record: &record,
                number: rows,
            }
            .expense(year)?,
        );

        if block.len() == BLOCK_ROWS && !send(std::mem::replace(&mut block, Vec::with_capacity(BLOCK_ROWS))) {
            return Ok(rows);
        }
    }
    if !block.is_empty() {
        send(block);
    }

    Ok(rows)
}

struct Row<'a> {
    record: &'a StringRecord,
    number: i32,
}

impl<'a> Row<'a> {
    fn expense(&self, year: i32) -> Result<Expense, Rejection> {
        if self.integer::<i32>(column::YEAR, Rule::Period)? != year {
            return Err(self.reject(Rule::Period, column::YEAR, "not the year of the file"));
        }
        let month = self.integer(column::MONTH, Rule::Period)?;
        if !(1..=12).contains(&month) {
            return Err(self.reject(Rule::Period, column::MONTH, "not a month"));
        }

        let document_cents = self.required_cents(column::DOCUMENT_VALUE)?;
        let net_cents = self.required_cents(column::NET_VALUE)?;
        if document_cents == 0 && net_cents != 0 {
            return Err(self.reject(
                Rule::ZeroDocument,
                column::DOCUMENT_VALUE,
                "zero, but the net amount is not",
            ));
        }

        let supplier_document = privacy::supplier_document(self.text(column::SUPPLIER_DOCUMENT)).ok_or_else(|| {
            self.reject(
                Rule::SupplierDocument,
                column::SUPPLIER_DOCUMENT,
                "neither 11 nor 14 digits",
            )
        })?;

        Ok(Expense {
            row_number: self.number,
            deputy_id: match self.text(column::DEPUTY_ID) {
                "" => None,
                _ => Some(self.integer(column::DEPUTY_ID, Rule::Value)?),
            },
            holder_name: self.owned(column::HOLDER_NAME),
            state: self.owned(column::STATE),
            party: self.owned(column::PARTY),
            year: year as i16,
            month,
            category_code: self.integer(column::CATEGORY_CODE, Rule::Value)?,
            category_name: self.owned(column::CATEGORY_NAME),
            subcategory_code: self.integer(column::SUBCATEGORY_CODE, Rule::Value)?,
            subcategory_name: self.owned(column::SUBCATEGORY_NAME),
            supplier_name: privacy::mask_sequences(self.text(column::SUPPLIER_NAME)),
            supplier_document,
            document_number: privacy::mask_valid_cpfs(self.text(column::DOCUMENT_NUMBER)),
            document_type: self.integer(column::DOCUMENT_TYPE, Rule::Value)?,
            issued_at: self
                .optional(column::ISSUED_AT)
                .map(|text| {
                    text.parse()
                        .map_err(|_| self.reject(Rule::Value, column::ISSUED_AT, "not a date"))
                })
                .transpose()?,
            document_cents,
            rejected_cents: self.cents(column::REJECTED_VALUE)?,
            net_cents,
            refunded_cents: self.cents(column::REFUNDED_VALUE)?,
            used_cents: usage::used_cents(document_cents, net_cents),
            route: privacy::mask_valid_cpfs(self.text(column::ROUTE)),
            source_document_id: self.optional(column::SOURCE_DOCUMENT_ID).map(str::to_owned),
            source_url: self.optional(column::SOURCE_URL).map(str::to_owned),
        })
    }

    fn text(&self, column: usize) -> &'a str {
        &self.record[column]
    }

    fn owned(&self, column: usize) -> String {
        self.text(column).to_owned()
    }

    fn optional(&self, column: usize) -> Option<&'a str> {
        Some(self.text(column)).filter(|text| !text.is_empty())
    }

    fn integer<T: FromStr>(&self, column: usize, rule: Rule) -> Result<T, Rejection> {
        self.text(column)
            .parse()
            .map_err(|_| self.reject(rule, column, "not an integer"))
    }

    fn cents(&self, column: usize) -> Result<Option<i64>, Rejection> {
        money::parse_cents(self.text(column)).map_err(|_| self.reject(Rule::Value, column, "not an amount"))
    }

    fn required_cents(&self, column: usize) -> Result<i64, Rejection> {
        self.cents(column)?
            .ok_or_else(|| self.reject(Rule::Value, column, "missing"))
    }

    fn reject(&self, rule: Rule, column: usize, problem: &str) -> Rejection {
        Rejection::at(rule, self.number, COLUMNS[column], problem)
    }
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn open_zip(zip: &[u8]) -> Result<Archive<'_>, Rejection> {
    ZipArchive::new(Cursor::new(zip)).map_err(|_| Rejection::new(Rule::UnreadableZip, "the ZIP can't be read"))
}

fn only_csv<'a, 'b>(archive: &'a mut Archive<'b>) -> Result<ZipFile<'a, Cursor<&'b [u8]>>, Rejection> {
    let unreadable = |_| Rejection::new(Rule::UnreadableZip, "the ZIP can't be read");
    let mut csvs = Vec::new();
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(unreadable)?;
        if file.name().map_err(unreadable)?.to_lowercase().ends_with(".csv") {
            csvs.push(index);
        }
    }
    let [index] = csvs[..] else {
        return Err(Rejection::new(
            Rule::UnreadableZip,
            format!("the ZIP must hold exactly one CSV, but it holds {}", csvs.len()),
        ));
    };

    archive.by_index(index).map_err(unreadable)
}

fn unreadable_zip(_: &io::Error) -> Rejection {
    Rejection::new(Rule::UnreadableZip, "the CSV can't be decompressed")
}

/// The reader's own message can quote the row, so only its kind and row are kept.
fn unreadable_row(error: &csv::Error) -> Rejection {
    // The header is record 0...
    let row = error.position().map_or(0, csv::Position::record);

    match error.kind() {
        ErrorKind::Io(error) => unreadable_zip(error),
        ErrorKind::Utf8 { .. } => Rejection::new(Rule::UnreadableRow, format!("row {row}: not UTF-8")),
        ErrorKind::UnequalLengths { len, .. } => {
            Rejection::new(Rule::UnreadableRow, format!("row {row}: {len} columns instead of 32"))
        }
        _ => Rejection::new(Rule::UnreadableRow, format!("row {row}: can't be read")),
    }
}
