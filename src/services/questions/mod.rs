//! Answers questions with the same numbers as the pages. Each answer says which months it adds up, what
//! limits its reading, and which page shows it. The fields have the names that whoever asks reads.

pub mod deputies;
pub mod methodology;
pub mod rankings;
pub mod suppliers;

use cota_core::card::{self, months_text};
use cota_core::timeline::{Month, NoRange, Period, Span, Timeline};
use schemars::JsonSchema;
use serde::Serialize;

use super::registry::content::date;
use super::site::filters::{EXPENSE_FILTERS, ExpenseFilter, month_code, read_month, read_period};
use super::site::notes;
use super::site::sharing::Site;
use super::site::states::{self, STATES};
use super::site::version::{self, Version};

/// Why a question has no answer.
#[derive(Debug)]
pub enum Problem {
    /// Something in the question, explained to whoever asked.
    Question(String),
    Internal(laravel::Error),
}

impl From<laravel::Error> for Problem {
    fn from(error: laravel::Error) -> Self {
        Self::Internal(error)
    }
}

pub type Result<T> = std::result::Result<T, Problem>;

fn question<T>(text: impl Into<String>) -> Result<T> {
    Err(Problem::Question(text.into()))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer<T> {
    pub resposta: T,
    /// Missing when the answer doesn't depend on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periodo: Option<Months>,
    /// What has to be told together with the numbers.
    pub avisos: Vec<String>,
    /// The pages that show the same numbers.
    pub comprovacao: Vec<Proof>,
    pub fonte: String,
    pub verificado_em: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Proof {
    pub tela: String,
    pub url: String,
}

/// The months of an answer.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Months {
    pub texto: String,
    pub primeiro_mes: String,
    pub ultimo_mes: String,
    /// Whether some of the months that were asked for aren't complete yet, and stayed out.
    pub ha_meses_parciais_de_fora: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observacao: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Amount {
    pub texto: String,
    pub centavos: i64,
}

impl From<i64> for Amount {
    fn from(cents: i64) -> Self {
        Self {
            texto: money(cents),
            centavos: cents,
        }
    }
}

/// As the pages write it, but with a common space.
fn money(cents: i64) -> String {
    card::money(cents).replace('\u{a0}', " ")
}

/// The months of a question, and the ones its answer adds up.
#[derive(Clone, Copy, Debug)]
struct Asked {
    span: Span,
    /// Without the months of a range that aren't settled, so the page goes on showing the same number.
    settled: Span,
    is_default: bool,
}

/// The version on the air, and what every answer says about it.
struct Context {
    version: Version,
    timeline: Timeline,
    site: Site,
}

impl Context {
    async fn current() -> Result<Self> {
        let version = version::current()
            .await?
            .ok_or_else(|| Problem::Question("O site ainda não tem dados. Tente de novo mais tarde.".into()))?;

        Ok(Self {
            timeline: version.timeline(),
            version,
            site: Site::current(),
        })
    }

    fn answer<T>(&self, resposta: T, periodo: Option<Months>, avisos: Vec<String>, proofs: Vec<Proof>) -> Answer<T> {
        Answer {
            resposta,
            periodo,
            avisos,
            comprovacao: proofs,
            fonte: "Dados Abertos da Câmara dos Deputados".into(),
            verificado_em: card::date(date(self.version.verified_on)),
        }
    }

    fn proof(&self, tela: impl Into<String>, path: &str) -> Proof {
        Proof {
            tela: tela.into(),
            url: self.site.absolute(path),
        }
    }

    /// Reads the months of a question. What isn't understood is never replaced by a guess.
    fn asked(&self, period: Option<&str>, months: (Option<&str>, Option<&str>), default: Period) -> Result<Asked> {
        let span = match (period, months) {
            (None, (None, None)) => {
                return Ok(Asked {
                    span: default.into(),
                    settled: default.into(),
                    is_default: true,
                });
            }
            (Some(_), (Some(_), _) | (_, Some(_))) => {
                return question("Use periodo, ou os meses de e ate, mas não os dois.");
            }
            (Some(period), (None, None)) => self.period(period)?.into(),
            (None, (Some(first), Some(last))) => self.range(first, last)?,
            (None, _) => return question("Um intervalo precisa dos dois meses, de e ate, no formato 2025-03."),
        };

        Ok(Asked {
            span,
            settled: self.timeline.only_settled(span),
            is_default: false,
        })
    }

    fn period(&self, text: &str) -> Result<Period> {
        read_period(Some(text.trim()), &self.timeline).ok_or_else(|| {
            let is_withheld =
                Period::parse(text.trim()).is_some_and(|period| self.timeline.withholds(period.months().0));
            if let Some(reason) = notes::withheld(&self.timeline).filter(|_| is_withheld) {
                return Problem::Question(reason);
            }
            let legislatures = self.timeline.legislatures().into_iter();
            let years: Vec<_> = legislatures
                .clone()
                .flat_map(|number| self.timeline.years(number))
                .map(|year| year.to_string())
                .collect();
            let terms: Vec<_> = legislatures
                .map(|number| {
                    let ((first, _), (last, _)) = Period::Legislature(number).months();

                    format!("{number} (mandato de {first} a {last})")
                })
                .collect();

            Problem::Question(format!(
                "O site só tem dados a partir de {}. Use um destes anos: {}. Ou uma legislatura: {}. Para meses, use de e ate.",
                self.first_month(),
                years.join(", "),
                terms.join(", ")
            ))
        })
    }

    /// The first month with data, such as `fevereiro de 2023`.
    fn first_month(&self) -> String {
        let first = Period::Legislature(self.timeline.legislatures()[0]).months().0;

        months_text(first, first)
    }

    fn range(&self, first: &str, last: &str) -> Result<Span> {
        let (Some(first), Some(last)) = (read_month(Some(first.trim())), read_month(Some(last.trim()))) else {
            return question("Mês desconhecido. Use ano e mês com números, como 2025-03.");
        };

        self.timeline.range(first, last).map_err(|reason| {
            Problem::Question(match reason {
                NoRange::Inverted => "O primeiro mês precisa vir antes do último.".into(),
                NoRange::Outside => format!(
                    "O site só tem dados a partir de {}, e não tem meses que ainda não começaram.",
                    self.first_month()
                ),
                NoRange::Withheld => notes::withheld(&self.timeline).unwrap_or_default(),
                NoRange::TwoLegislatures => {
                    "Um intervalo não pode juntar duas legislaturas, que começam em fevereiro. Pergunte por cada uma."
                        .into()
                }
            })
        })
    }

    /// The settled months of a question, or why there are none.
    fn settled(&self, asked: Asked) -> Result<Months> {
        let Some((first, last)) = self.timeline.settled(asked.span) else {
            let reason = notes::cut_range(&self.timeline, asked.span)
                .unwrap_or_else(|| "Ainda não há mês com dados completos nesse período.".into());

            return question(reason);
        };
        let is_closed = self.timeline.is_closed(asked.span);
        let note = notes::cut_range(&self.timeline, asked.span).or_else(|| {
            (!is_closed).then(|| {
                format!(
                    "Conta só meses consolidados, até {}. Os meses seguintes ainda podem receber notas.",
                    months_text(last, last)
                )
            })
        });

        Ok(months(asked, (first, last), !is_closed, note))
    }

    /// What limits the reading of the months of a question.
    fn notes(&self, asked: Asked) -> Vec<String> {
        notes::about_range(&self.timeline, asked.span)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

fn months(asked: Asked, (first, last): (Month, Month), has_partial_out: bool, note: Option<String>) -> Months {
    let default = asked
        .is_default
        .then(|| "Nenhum período foi pedido, então este é o padrão do site.".to_owned());

    Months {
        texto: months_text(first, last),
        primeiro_mes: month_code(first),
        ultimo_mes: month_code(last),
        ha_meses_parciais_de_fora: has_partial_out,
        observacao: match (default, note) {
            (Some(default), Some(note)) => Some(format!("{default} {note}")),
            (default, note) => default.or(note),
        },
    }
}

/// The codes of the ranking, where flights have the ones of official missions.
fn read_expense(code: Option<&str>) -> Result<Option<ExpenseFilter>> {
    let Some(code) = code else {
        return Ok(None);
    };
    let found = EXPENSE_FILTERS.into_iter().find(|filter| filter.code == code.trim());

    match found {
        Some(filter) => Ok(Some(filter)),
        None => question(format!(
            "Tipo de despesa desconhecido. Use um destes: {}.",
            EXPENSE_FILTERS.map(|filter| filter.code).join(", ")
        )),
    }
}

fn read_state(code: Option<&str>) -> Result<Option<&'static str>> {
    let Some(code) = code else {
        return Ok(None);
    };
    let found = STATES
        .iter()
        .find(|(state, ..)| state.eq_ignore_ascii_case(code.trim()));

    match found {
        Some((state, ..)) => Ok(Some(state)),
        None => question("Estado desconhecido. Use a sigla, como SP."),
    }
}

fn state_name(code: &str) -> String {
    states::name(code).unwrap_or_default().into()
}
