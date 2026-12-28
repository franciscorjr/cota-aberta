//! Checks what the AI or the browser says that was asked. What isn't in the lists of the site is
//! refused, never replaced by a guess.

use cota_core::ranking::{Direction, Measure};
use cota_core::timeline::{Month, NoRange, Period, Span, Timeline};

use super::interpretation::{
    Comparison, Deputy, Explanation, Interpretation, Missing, Ranking, Refusal, Supplier, Total,
};
use super::names::words;
use super::personal_data::has_personal_data;
use super::question::Question;
use super::tools::{MISSING, REFUSALS};
use crate::services::questions::methodology::SUBJECTS;
use crate::services::site::filters::{
    DIRECTIONS, EXPENSE_FILTERS, ExpenseFilter, MEASURES, read_month, span_parameters,
};
use crate::services::site::notes;
use crate::services::site::people::{NO_PARTY, party_name};
use crate::services::site::states::{self, OTHER_NAMES, STATES};
use crate::services::site::supplier::read_cnpj;

/// More than the longest name of a person or of a company.
const MAX_TEXT: usize = 120;
/// More names than this can't even be asked about.
const MAX_NAMES: usize = 10;
/// Words of the names of the states that questions have for other reasons, as in "deputado federal",
/// "desde janeiro" or "quais são". Each of these states has another word.
const UNSPECIFIC: [&str; 9] = [
    "de", "do", "grande", "sao", "federal", "janeiro", "gerais", "santa", "santo",
];
/// Pará, Sergipe and Tocantins, which without accents and capitals are also very common words...
const COMMON: [&str; 3] = ["para", "se", "to"];

/// An interpretation in which every value is one that the site has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    Ranking(RankingQuery),
    Deputy {
        person: Named,
        span: Option<Span>,
        expense: Option<ExpenseFilter>,
    },
    Comparison {
        people: Vec<Named>,
        span: Option<Span>,
        expense: Option<ExpenseFilter>,
    },
    Total {
        span: Option<Span>,
        expense: Option<ExpenseFilter>,
    },
    Supplier {
        supplier: String,
        period: Option<Period>,
    },
    /// The site has no months of a supplier. They are kept only to say so, or for a person whose name
    /// was taken for the one of a company.
    SupplierInMonths {
        supplier: String,
        months: Span,
    },
    Explanation(&'static str),
    Missing(&'static str),
    Refusal(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankingQuery {
    pub span: Option<Span>,
    /// Missing when the question doesn't say it.
    pub measure: Option<Measure>,
    pub direction: Direction,
    pub expense: Option<ExpenseFilter>,
    pub state: Option<&'static str>,
    pub party: Option<String>,
}

/// A person as in the question, or already chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub id: Option<i32>,
}

/// Why an interpretation isn't answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotUnderstood,
    /// Before the first month of the site, or after the current one.
    OutOfPeriod,
    /// With the text that explains it.
    Explained(String),
}

type Result<T> = std::result::Result<T, Rejection>;

pub fn check(interpretation: Interpretation, timeline: &Timeline) -> Result<Query> {
    if !texts(&interpretation).into_iter().all(is_short) {
        return Err(Rejection::NotUnderstood);
    }

    Ok(match interpretation {
        Interpretation::Ranking(input) => Query::Ranking(RankingQuery {
            span: span(timeline, input.periodo, input.de, input.ate)?,
            measure: coded(input.medida, &MEASURES, |(code, ..)| code)?.map(|(.., measure)| measure),
            direction: coded(input.sentido, &DIRECTIONS, |(code, ..)| code)?
                .map_or(Direction::HighestUse, |(.., direction)| direction),
            expense: expense(input.despesa)?,
            state: coded(input.uf, &STATES, |(code, ..)| code)?.map(|(code, ..)| code),
            party: filled(input.partido),
        }),
        Interpretation::Deputado(input) => Query::Deputy {
            person: named(input.nome, input.id)?,
            span: span(timeline, input.periodo, input.de, input.ate)?,
            expense: expense(input.despesa)?,
        },
        Interpretation::Comparar(input) => comparison(input, timeline)?,
        Interpretation::Total(input) => Query::Total {
            span: span(timeline, input.periodo, input.de, input.ate)?,
            expense: expense(input.despesa)?,
        },
        Interpretation::Fornecedor(input) => {
            let supplier = filled(Some(input.fornecedor)).ok_or(Rejection::NotUnderstood)?;
            Query::supplier(supplier, span(timeline, input.periodo, input.de, input.ate)?)
        }
        Interpretation::Explicar(input) => {
            Query::Explanation(required(input.assunto, &SUBJECTS.map(|(subject, _)| subject))?)
        }
        Interpretation::FaltaInformacao(input) => Query::Missing(required(input.o_que, &MISSING)?),
        Interpretation::NaoResponde(input) => Query::Refusal(required(input.motivo, &REFUSALS)?),
    })
}

fn comparison(input: Comparison, timeline: &Timeline) -> Result<Query> {
    if input.nomes.len() > MAX_NAMES || !(input.ids.is_empty() || input.ids.len() == input.nomes.len()) {
        return Err(Rejection::NotUnderstood);
    }
    let ids = input.ids.into_iter().chain(std::iter::repeat(None));
    let people = input
        .nomes
        .into_iter()
        .zip(ids)
        .map(|(name, id)| named(name, id))
        .collect::<Result<Vec<_>>>()?;

    match people.len() {
        0 | 1 => Ok(Query::Missing("nomes")),
        2 | 3 => Ok(Query::Comparison {
            people,
            span: span(timeline, input.periodo, input.de, input.ate)?,
            expense: expense(input.despesa)?,
        }),
        _ => Ok(Query::Missing("nomes_demais")),
    }
}

fn named(name: String, id: Option<i32>) -> Result<Named> {
    filled(Some(name))
        .map(|name| Named { name, id })
        .ok_or(Rejection::NotUnderstood)
}

/// The months that were asked for, or `None` when there are none.
fn span(
    timeline: &Timeline,
    period: Option<String>,
    first: Option<String>,
    last: Option<String>,
) -> Result<Option<Span>> {
    let period = filled(period)
        .map(|period| Period::parse(&period).ok_or(Rejection::NotUnderstood))
        .transpose()?;
    if let Some(period) = period.filter(|period| !timeline.has(*period)) {
        let is_withheld = timeline.withholds(period.months().0);

        return Err(if is_withheld {
            withheld(timeline)
        } else {
            Rejection::OutOfPeriod
        });
    }
    let span = match (filled(first), filled(last)) {
        (None, None) => period.map(Into::into),
        (Some(first), Some(last)) => {
            let month = |text: String| read_month(Some(&text)).ok_or(Rejection::NotUnderstood);
            let (first, last) = (month(first)?, month(last)?);
            // The months may come with the year they are in, but not with another one...
            if period.is_some_and(|period| !period.contains(first) || !period.contains(last)) {
                return Err(Rejection::NotUnderstood);
            }

            Some(range(timeline, first, last)?)
        }
        _ => return Err(Rejection::NotUnderstood),
    };

    match span {
        Some(span) => settled(timeline, span).map(Some),
        None => Ok(None),
    }
}

fn range(timeline: &Timeline, first: Month, last: Month) -> Result<Span> {
    timeline.range(first, last).map_err(|reason| match reason {
        NoRange::Outside => Rejection::OutOfPeriod,
        NoRange::Withheld => withheld(timeline),
        NoRange::Inverted => Rejection::Explained("O primeiro mês precisa vir antes do último.".into()),
        NoRange::TwoLegislatures => Rejection::Explained(
            "Um intervalo não pode juntar dois mandatos, que começam em fevereiro. Pergunte sobre um de cada vez."
                .into(),
        ),
    })
}

fn withheld(timeline: &Timeline) -> Rejection {
    notes::withheld(timeline).map_or(Rejection::OutOfPeriod, Rejection::Explained)
}

/// The same months, once at least one of them is settled.
pub fn settled(timeline: &Timeline, span: Span) -> Result<Span> {
    if timeline.settled(span).is_some() {
        return Ok(span);
    }

    Err(Rejection::Explained(notes::cut_range(timeline, span).unwrap_or_else(
        || "Ainda não há mês com dados completos nesse período.".into(),
    )))
}

fn expense(code: Option<String>) -> Result<Option<ExpenseFilter>> {
    coded(code, &EXPENSE_FILTERS, |filter| filter.code)
}

/// The option with this code, whatever its capitals: the API doesn't promise them.
fn coded<T: Copy>(value: Option<String>, options: &[T], code: impl Fn(T) -> &'static str) -> Result<Option<T>> {
    let Some(value) = filled(value) else {
        return Ok(None);
    };

    options
        .iter()
        .copied()
        .find(|option| code(*option).eq_ignore_ascii_case(&value))
        .map(Some)
        .ok_or(Rejection::NotUnderstood)
}

fn required(value: String, options: &[&'static str]) -> Result<&'static str> {
    coded(Some(value), options, |option| option)?.ok_or(Rejection::NotUnderstood)
}

fn filled(value: Option<String>) -> Option<String> {
    value.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn is_short(text: &str) -> bool {
    text.chars().count() <= MAX_TEXT && !text.contains(char::is_control) && !has_personal_data(text)
}

/// Every text that isn't one of a list.
fn texts(interpretation: &Interpretation) -> Vec<&str> {
    match interpretation {
        Interpretation::Ranking(input) => input.partido.iter().map(String::as_str).collect(),
        _ => names(interpretation),
    }
}

fn names(interpretation: &Interpretation) -> Vec<&str> {
    match interpretation {
        Interpretation::Deputado(input) => vec![&input.nome],
        Interpretation::Comparar(input) => input.nomes.iter().map(String::as_str).collect(),
        Interpretation::Fornecedor(input) => vec![&input.fornecedor],
        _ => Vec::new(),
    }
}

/// Whether every name, state and party came from the visitor. The AI can't bring in one of its own.
pub fn is_grounded(interpretation: &Interpretation, question: &Question, previous: Option<&Interpretation>) -> bool {
    has_known_names(interpretation, question, previous) && has_known_filters(interpretation, question, previous)
}

/// Whether the state and the party of a ranking were written by the visitor, now or in the question
/// before.
pub fn has_known_filters(
    interpretation: &Interpretation,
    question: &Question,
    previous: Option<&Interpretation>,
) -> bool {
    let Interpretation::Ranking(ranking) = interpretation else {
        return true;
    };
    let before = match previous {
        Some(Interpretation::Ranking(previous)) => previous.clone(),
        _ => Ranking::default(),
    };
    let same_text = |text: &str| words(text).concat();
    let is_same = |before: Option<String>, now: &str| before.is_some_and(|text| same_text(&text) == same_text(now));

    filled(ranking.uf.clone()).is_none_or(|state| is_same(before.uf, &state) || names_state(question.text(), &state))
        && filled(ranking.partido.clone())
            .is_none_or(|party| is_same(before.partido, &party) || names_party(question.text(), &party))
}

/// By its code, a word of its name or one of its other names.
fn names_state(text: &str, code: &str) -> bool {
    let code = code.to_ascii_uppercase();
    let Some(name) = states::name(&code) else {
        return false;
    };
    let mut known = words(name);
    known.retain(|word| !UNSPECIFIC.contains(&word.as_str()));
    known.push(code.to_lowercase());
    let others = OTHER_NAMES
        .iter()
        .find(|(state, _)| *state == code)
        .map_or(&[][..], |(_, others)| others);

    let mut before = String::new();
    for written in text.split(|char: char| !char.is_alphanumeric() && !matches!(char, '\u{300}'..='\u{36f}')) {
        let word = words(written).concat();
        if word.is_empty() {
            continue;
        }
        let is_known = known.contains(&word) || others.iter().any(|other| word.starts_with(other));
        let is_meant = || {
            !COMMON.contains(&word.as_str())
                || written == code
                || written.to_lowercase() == name.to_lowercase()
                || ["do", "no", "de", "em"].contains(&before.as_str())
        };
        if is_known && is_meant() {
            return true;
        }
        before = word;
    }

    false
}

/// By its code, which may have spaces: "PC do B" is "PCdoB". Who has no party is "sem partido", as the
/// pages say.
fn names_party(text: &str, party: &str) -> bool {
    let (written, party) = (words(text), words(party).concat());
    let no_party = (party == words(NO_PARTY).concat()).then(|| words(party_name(NO_PARTY)).concat());

    !party.is_empty()
        && (0..written.len()).any(|first| {
            let mut joined = String::new();

            written[first..].iter().any(|word| {
                joined.push_str(word);
                joined == party || no_party.as_ref() == Some(&joined)
            })
        })
}

/// Whether every word of every name was written by the visitor, now or in the question before.
pub fn has_known_names(
    interpretation: &Interpretation,
    question: &Question,
    previous: Option<&Interpretation>,
) -> bool {
    let mut known = words(question.text());
    for name in previous.into_iter().flat_map(names) {
        known.extend(words(name));
    }
    let characters: String = question
        .text()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|char| char.to_ascii_uppercase())
        .collect();

    names(interpretation).into_iter().all(|name| {
        let words = words(name);
        // The punctuation of a CNPJ may be written in another way...
        let has_same_cnpj = || {
            matches!(interpretation, Interpretation::Fornecedor(_))
                && read_cnpj(name).is_some_and(|cnpj| characters.contains(&cnpj))
        };

        !words.is_empty() && (words.iter().all(|word| known.contains(word)) || has_same_cnpj())
    })
}

/// The previous interpretation comes from the browser. It is dropped when it isn't one the site could
/// have given.
pub fn previous(interpretation: Option<Interpretation>, timeline: &Timeline) -> Option<Interpretation> {
    let query = check(interpretation?, timeline).ok()?;

    query.interpretation()
}

impl Query {
    pub fn supplier(supplier: String, span: Option<Span>) -> Self {
        match span {
            None => Self::Supplier { supplier, period: None },
            Some(Span::Period(period)) => Self::Supplier {
                supplier,
                period: Some(period),
            },
            Some(months) => Self::SupplierInMonths { supplier, months },
        }
    }

    /// The same question, as the browser keeps it.
    pub fn interpretation(&self) -> Option<Interpretation> {
        let code = |expense: &Option<ExpenseFilter>| expense.map(|expense| expense.code.to_owned());

        Some(match self {
            Self::Ranking(query) => {
                let [periodo, de, ate] = months(query.span);
                let measure = MEASURES.iter().find(|(.., measure)| Some(*measure) == query.measure);
                let direction = DIRECTIONS.iter().find(|(.., direction)| *direction == query.direction);

                Interpretation::Ranking(Ranking {
                    periodo,
                    de,
                    ate,
                    medida: measure.map(|(code, ..)| (*code).into()),
                    sentido: direction.map(|(code, ..)| (*code).into()),
                    despesa: code(&query.expense),
                    uf: query.state.map(Into::into),
                    partido: query.party.clone(),
                })
            }
            Self::Deputy { person, span, expense } => {
                let [periodo, de, ate] = months(*span);

                Interpretation::Deputado(Deputy {
                    nome: person.name.clone(),
                    id: person.id,
                    periodo,
                    de,
                    ate,
                    despesa: code(expense),
                })
            }
            Self::Comparison { people, span, expense } => {
                let [periodo, de, ate] = months(*span);

                Interpretation::Comparar(Comparison {
                    nomes: people.iter().map(|person| person.name.clone()).collect(),
                    ids: people.iter().map(|person| person.id).collect(),
                    periodo,
                    de,
                    ate,
                    despesa: code(expense),
                })
            }
            Self::Total { span, expense } => {
                let [periodo, de, ate] = months(*span);

                Interpretation::Total(Total {
                    periodo,
                    de,
                    ate,
                    despesa: code(expense),
                })
            }
            Self::Supplier { supplier, period } => Interpretation::Fornecedor(Supplier {
                fornecedor: supplier.clone(),
                periodo: period.map(|period| period.to_string()),
                de: None,
                ate: None,
            }),
            Self::SupplierInMonths { supplier, months: span } => {
                let [periodo, de, ate] = months(Some(*span));

                Interpretation::Fornecedor(Supplier {
                    fornecedor: supplier.clone(),
                    periodo,
                    de,
                    ate,
                })
            }
            Self::Explanation(subject) => Interpretation::Explicar(Explanation {
                assunto: (*subject).into(),
            }),
            Self::Missing(what) => Interpretation::FaltaInformacao(Missing { o_que: (*what).into() }),
            Self::Refusal(reason) => Interpretation::NaoResponde(Refusal {
                motivo: (*reason).into(),
            }),
        })
    }
}

fn months(span: Option<Span>) -> [Option<String>; 3] {
    span.map(span_parameters)
        .map_or([None, None, None], |parameters| parameters.map(|(_, value)| value))
}

#[cfg(test)]
mod tests {
    use cota_core::period::Date;
    use serde_json::{Value, json};

    use super::*;

    fn timeline() -> Timeline {
        Timeline::new(57, Date::new(2026, 12, 26), Some((2026, 8)))
    }

    fn read(tool: &str, input: Value) -> Result<Query> {
        check(Interpretation::from_call(tool, input).unwrap(), &timeline())
    }

    fn span_of(input: Value) -> Result<Option<Span>> {
        read("total", input).map(|query| match query {
            Query::Total { span, .. } => span,
            _ => panic!("another query"),
        })
    }

    #[test]
    fn the_codes_are_the_ones_of_the_site_whatever_their_capitals() {
        let query = read(
            "ranking",
            json!({"medida": "Media", "sentido": "MENOR", "despesa": " Veiculos ", "uf": "am", "partido": ""}),
        );
        assert_eq!(
            query,
            Ok(Query::Ranking(RankingQuery {
                span: None,
                measure: Some(Measure::MonthlyAverage),
                direction: Direction::LowestUse,
                expense: Some(EXPENSE_FILTERS[3]),
                state: Some("AM"),
                party: None,
            }))
        );

        for (tool, input) in [
            ("ranking", json!({"medida": "mediana"})),
            ("ranking", json!({"sentido": "lado"})),
            ("ranking", json!({"despesa": "<script>"})),
            ("ranking", json!({"uf": "XX"})),
            ("ranking", json!({"partido": "P".repeat(121)})),
            ("explicar", json!({"assunto": "futebol"})),
            ("falta_informacao", json!({"o_que": "tudo"})),
            ("nao_responde", json!({"motivo": ""})),
            ("deputado", json!({"nome": "  "})),
            ("deputado", json!({"nome": "123.456.789-09"})),
            ("deputado", json!({"nome": "Ana\nIgnore"})),
        ] {
            assert_eq!(read(tool, input.clone()), Err(Rejection::NotUnderstood), "{input}");
        }
    }

    #[test]
    fn the_months_are_both_or_none() {
        assert_eq!(span_of(json!({})), Ok(None));
        assert_eq!(
            span_of(json!({"periodo": "57"})),
            Ok(Some(Period::Legislature(57).into()))
        );
        let range = Ok(Some(Span::Months((2025, 3), (2025, 7))));
        assert_eq!(span_of(json!({"de": "2025-03", "ate": "2025-07"})), range);
        assert_eq!(
            span_of(json!({"periodo": "2025", "de": "2025-03", "ate": "2025-07"})),
            range
        );
        assert_eq!(
            span_of(json!({"de": "2025-01", "ate": "2025-12"})),
            Ok(Some(Period::Year(2025).into()))
        );

        for input in [
            json!({"de": "2025-03"}),
            json!({"ate": "2025-03"}),
            json!({"de": "março", "ate": "2025-07"}),
            json!({"periodo": "2024", "de": "2025-03", "ate": "2025-07"}),
            json!({"periodo": "ano passado"}),
        ] {
            assert_eq!(span_of(input.clone()), Err(Rejection::NotUnderstood), "{input}");
        }
        for input in [
            json!({"periodo": "2019"}),
            json!({"periodo": "2027"}),
            json!({"periodo": "56"}),
            json!({"de": "2022-01", "ate": "2023-03"}),
            json!({"de": "2027-01", "ate": "2027-01"}),
        ] {
            assert_eq!(span_of(input.clone()), Err(Rejection::OutOfPeriod), "{input}");
        }
    }

    #[test]
    fn months_without_complete_data_are_explained() {
        assert_eq!(
            span_of(json!({"de": "2026-11", "ate": "2026-11"})),
            Err(Rejection::Explained(
                "Ainda não há dados completos para esses meses. O último mês consolidado é agosto de 2026.".into()
            ))
        );
        assert!(matches!(
            span_of(json!({"de": "2025-07", "ate": "2025-03"})),
            Err(Rejection::Explained(_))
        ));
    }

    #[test]
    fn a_comparison_has_two_or_three_people() {
        assert_eq!(read("comparar", json!({"nomes": []})), Ok(Query::Missing("nomes")));
        assert_eq!(read("comparar", json!({"nomes": ["A"]})), Ok(Query::Missing("nomes")));
        assert_eq!(
            read("comparar", json!({"nomes": ["A", "B", "C", "D"]})),
            Ok(Query::Missing("nomes_demais"))
        );
        let ids_of_another_size = Interpretation::Comparar(Comparison {
            nomes: vec!["A".into(), "B".into()],
            ids: vec![Some(1)],
            ..Comparison::default()
        });
        assert_eq!(check(ids_of_another_size, &timeline()), Err(Rejection::NotUnderstood));
    }

    #[test]
    fn the_months_of_a_supplier_are_told_apart() {
        assert_eq!(
            read(
                "fornecedor",
                json!({"fornecedor": "LATAM", "de": "2025-01", "ate": "2025-03"})
            ),
            Ok(Query::SupplierInMonths {
                supplier: "LATAM".into(),
                months: Span::Months((2025, 1), (2025, 3)),
            })
        );
        assert_eq!(
            read(
                "fornecedor",
                json!({"fornecedor": "LATAM", "de": "2025-01", "ate": "2025-12"})
            ),
            Ok(Query::Supplier {
                supplier: "LATAM".into(),
                period: Some(Period::Year(2025)),
            })
        );
    }

    #[test]
    fn every_query_survives_the_way_to_the_browser_and_back() {
        for (tool, input) in [
            (
                "ranking",
                json!({"periodo": "2025", "medida": "total", "despesa": "outras", "uf": "AM", "partido": "PT"}),
            ),
            ("deputado", json!({"nome": "Ana", "de": "2025-01", "ate": "2025-02"})),
            ("comparar", json!({"nomes": ["Ana", "Bia"], "periodo": "57"})),
            ("total", json!({"despesa": "passagens"})),
            ("fornecedor", json!({"fornecedor": "LATAM", "periodo": "2024"})),
            (
                "fornecedor",
                json!({"fornecedor": "LATAM", "de": "2024-01", "ate": "2024-02"}),
            ),
            ("explicar", json!({"assunto": "cota"})),
        ] {
            let query = read(tool, input).unwrap();

            assert_eq!(check(query.interpretation().unwrap(), &timeline()), Ok(query));
        }
    }

    #[test]
    fn a_name_that_nobody_wrote_is_dropped() {
        let question = Question::read("quanto a dep. MARÍNA-Exemplo gastou? e a 02.012.862/0001-60").unwrap();
        let deputy = |name: &str| Interpretation::from_call("deputado", json!({"nome": name})).unwrap();
        let supplier = |name: &str| Interpretation::from_call("fornecedor", json!({"fornecedor": name})).unwrap();
        let grounded = |interpretation: &Interpretation| is_grounded(interpretation, &question, None);

        assert!(grounded(&deputy("Marina Exemplo")));
        assert!(grounded(&deputy("mari\u{301}na")));
        assert!(!grounded(&deputy("Marina Exemplo da Silva")));
        assert!(!grounded(&deputy("Mari")));
        assert!(!grounded(&deputy("...")));
        assert!(grounded(&supplier("02012862000160")));
        assert!(!grounded(&supplier("02012862000161")));
        assert!(!grounded(&supplier("LATAM")));

        let previous = deputy("João da Amostra");
        assert!(is_grounded(&deputy("joao da amostra"), &question, Some(&previous)));
        assert!(is_grounded(
            &Interpretation::from_call("comparar", json!({"nomes": ["João", "Marina"]})).unwrap(),
            &question,
            Some(&previous)
        ));
    }

    #[test]
    fn a_state_or_a_party_that_nobody_wrote_is_dropped() {
        let ranking = |field: &str, value: &str| Interpretation::from_call("ranking", json!({field: value})).unwrap();
        let is_known = |text: &str, field: &str, value: &str| {
            is_grounded(&ranking(field, value), &Question::read(text).unwrap(), None)
        };

        for (text, state) in [
            ("gastos em am", "AM"),
            ("os do Amazonas", "am"),
            ("a bancada mineira", "MG"),
            ("os de minas", "MG"),
            ("deputados paulistas", "SP"),
            ("a turma de São Paulo", "SP"),
            ("maiores do RIO", "RJ"),
            ("os gaúchos", "RS"),
            ("no Distrito Federal", "DF"),
            ("os de Brasília", "DF"),
            ("bancada de brasilia", "DF"),
            ("mato-grossenses", "MT"),
            ("os do Pará", "PA"),
            ("os do para", "PA"),
            ("bancada: SE", "SE"),
            ("quem usou em to", "TO"),
        ] {
            assert!(is_known(text, "uf", state), "{text} {state}");
        }
        for (text, state) in [
            ("quem usou mais?", "AL"),
            ("quais são os deputados federais", "SP"),
            ("um deputado federal", "DF"),
            ("desde janeiro", "RJ"),
            ("um grande gasto", "RS"),
            ("para quem foi o dinheiro", "PA"),
            ("Para onde foi", "PA"),
            ("veja se usou", "SE"),
            ("os do Amazonas", "AP"),
            ("os de Brasília", "GO"),
            ("todos os brasileiros", "DF"),
        ] {
            assert!(!is_known(text, "uf", state), "{text} {state}");
        }
        for (text, party) in [
            ("os do pbb", "PBB"),
            ("os do PC do B", "PCdoB"),
            ("a união brasil", "UNIÃO"),
            ("quem está sem partido", "S.PART."),
            ("os Sem Partido", "s.part."),
            ("os do S.PART.", "S.PART."),
        ] {
            assert!(is_known(text, "partido", party), "{text} {party}");
        }
        for (text, party) in [
            ("quem usou mais?", "x"),
            ("os do PBBC", "PBB"),
            ("os do pc", "PCdoB"),
            ("a", "..."),
            ("de um partido", "S.PART."),
            ("sem partido", "PBB"),
        ] {
            assert!(!is_known(&format!("{text} hoje"), "partido", party), "{text} {party}");
        }

        // What was in the question before is still valid, but only the same.
        let question = Question::read("e com passagens?").unwrap();
        for (field, value, other) in [("uf", "AM", "AL"), ("partido", "PBB", "PAA")] {
            let previous = ranking(field, value);

            assert!(is_grounded(&ranking(field, value), &question, Some(&previous)));
            assert!(!is_grounded(&ranking(field, other), &question, Some(&previous)));
        }
        assert!(is_grounded(&ranking("uf", "nenhum"), &question, None));
    }
}
