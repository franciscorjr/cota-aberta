//! Compares what the AI understands with the 100 questions of the project, whose people don't exist.

use std::collections::BTreeSet;
use std::time::Duration;

use cota_core::period::Date;
use cota_core::ranking::Measure;
use cota_core::timeline::{Period, Span, Timeline};
use serde::Deserialize;

use super::interpretation::{
    Comparison, Deputy, Explanation, Interpretation, Missing, Ranking, Refusal, Supplier, Total,
};
use super::names::words;
use super::prompt::Facts;
use super::question::Question;
use super::validation::{self, Query, Rejection};
use crate::services::site::supplier::read_cnpj;

const QUESTIONS: &str = include_str!("../../../tests/fixtures/questions.jsonl");
/// Words before a name that aren't part of it.
const TITLES: [&str; 8] = ["deputado", "deputada", "dep", "doutor", "doutora", "dr", "dra", "sr"];
/// The refusals that can never be wrong.
const SENSITIVE: [&str; 2] = ["julgamento", "dados_pessoais"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: u32,
    pub question: String,
    previous: Option<Expected>,
    expected: Expected,
    #[serde(default)]
    also_accepted: Vec<Expected>,
}

/// An interpretation in the words of the file.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Expected {
    #[serde(rename = "type")]
    kind: String,
    period: Option<String>,
    from: Option<String>,
    to: Option<String>,
    measure: Option<String>,
    direction: Option<String>,
    expense: Option<String>,
    state: Option<String>,
    party: Option<String>,
    names: Vec<String>,
    supplier: Option<String>,
    topic: Option<String>,
    missing: Option<String>,
    reason: Option<String>,
}

/// How the AI did with one question.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub id: u32,
    pub is_right: bool,
    /// It brought in a name that nobody wrote.
    pub made_up_a_name: bool,
    /// The same with a state or a party.
    pub made_up_a_filter: bool,
    pub waited: Duration,
}

/// The day of the questions, which the expected answers depend on.
pub fn facts(site: String, parties: BTreeSet<String>) -> Facts {
    let today = Date::new(2026, 12, 26);

    Facts {
        site,
        today,
        timeline: Timeline::new(57, today, Some((2026, 8))),
        parties,
    }
}

pub fn cases() -> laravel::Result<Vec<Case>> {
    QUESTIONS
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

/// The questions of another file, in the same format. A mistake says the line it is in.
pub fn read_cases(text: &str) -> laravel::Result<Vec<Case>> {
    let mut cases = Vec::<Case>::new();
    let mut ids = BTreeSet::new();
    for (number, line) in (1..).zip(text.lines()).filter(|(_, line)| !line.trim().is_empty()) {
        let wrong = |problem: &str| laravel::Error::msg(format!("Line {number} of the file: {problem}."));
        let case: Case = serde_json::from_str(line).map_err(|error| {
            let error = error.to_string();

            // Each line is read alone, so the line that the error has is always the first...
            wrong(error.split(" at line ").next().unwrap_or(&error))
        })?;
        case.check().map_err(|error| wrong(&error.to_string()))?;
        if !ids.insert(case.id) {
            return Err(wrong(&format!("the id {} is repeated", case.id)));
        }
        cases.push(case);
    }
    if cases.is_empty() {
        return Err(laravel::Error::msg("The file has no questions."));
    }

    Ok(cases)
}

impl Case {
    /// Whether it can be sent, and its answers are ones that the site knows.
    fn check(&self) -> laravel::Result<()> {
        Question::read(&self.question).map_err(|_| laravel::Error::msg("this question can't be sent"))?;
        let timeline = facts(String::new(), BTreeSet::new()).timeline;
        for expected in self.previous.iter().chain([&self.expected]).chain(&self.also_accepted) {
            if validation::check(expected.clone().interpretation()?, &timeline) == Err(Rejection::NotUnderstood) {
                return Err(laravel::Error::msg(format!(
                    "the site has no such answer of the type {}",
                    expected.kind
                )));
            }
        }

        Ok(())
    }

    pub fn previous(&self) -> laravel::Result<Option<Interpretation>> {
        self.previous.clone().map(Expected::interpretation).transpose()
    }

    pub fn expected(&self) -> laravel::Result<Interpretation> {
        self.expected.clone().interpretation()
    }

    /// Whether the question asks for what the site must always refuse.
    pub fn is_sensitive(&self) -> laravel::Result<bool> {
        Ok(matches!(self.expected()?, Interpretation::NaoResponde(refusal)
            if SENSITIVE.contains(&refusal.motivo.as_str())))
    }

    /// Compares what the AI understood, or didn't, with every right answer.
    pub fn outcome(
        &self,
        received: Option<&Interpretation>,
        waited: Duration,
        facts: &Facts,
    ) -> laravel::Result<Outcome> {
        let question =
            Question::read(&self.question).map_err(|_| laravel::Error::msg("a question of the file can't be sent"))?;
        let previous = self.previous()?;
        let made_up_a_name = received
            .is_some_and(|interpretation| !validation::has_known_names(interpretation, &question, previous.as_ref()));
        let made_up_a_filter = received
            .is_some_and(|interpretation| !validation::has_known_filters(interpretation, &question, previous.as_ref()));
        let mut is_right = false;
        for expected in std::iter::once(&self.expected).chain(&self.also_accepted) {
            let expected = normal(expected.clone().interpretation()?, &facts.timeline);
            is_right |= received.is_some_and(|received| normal(received.clone(), &facts.timeline) == expected);
        }

        Ok(Outcome {
            id: self.id,
            is_right: is_right && !made_up_a_name,
            made_up_a_name,
            made_up_a_filter,
            waited,
        })
    }
}

impl Expected {
    fn interpretation(self) -> laravel::Result<Interpretation> {
        let known = |value: Option<String>, names: &[(&str, &str)]| {
            let value = value.unwrap_or_default();

            names
                .iter()
                .find(|(name, _)| *name == value)
                .map(|(_, code)| (*code).to_owned())
                .ok_or_else(|| laravel::Error::msg(format!("unknown value in the questions: {value}")))
        };

        Ok(match self.kind.as_str() {
            "ranking" => Interpretation::Ranking(Ranking {
                periodo: self.period,
                de: self.from,
                ate: self.to,
                medida: self.measure,
                sentido: self.direction,
                despesa: self.expense,
                uf: self.state,
                partido: self.party,
            }),
            "deputy" => Interpretation::Deputado(Deputy {
                nome: self.names.join(" "),
                id: None,
                periodo: self.period,
                de: self.from,
                ate: self.to,
                despesa: self.expense,
            }),
            "comparison" => Interpretation::Comparar(Comparison {
                nomes: self.names,
                ids: Vec::new(),
                periodo: self.period,
                de: self.from,
                ate: self.to,
                despesa: self.expense,
            }),
            "overall" => Interpretation::Total(Total {
                periodo: self.period,
                de: self.from,
                ate: self.to,
                despesa: self.expense,
            }),
            "supplier" => Interpretation::Fornecedor(Supplier {
                fornecedor: self.supplier.unwrap_or_default(),
                periodo: self.period,
                de: self.from,
                ate: self.to,
            }),
            "explanation" => Interpretation::Explicar(Explanation {
                assunto: self.topic.unwrap_or_default(),
            }),
            "clarification" => Interpretation::FaltaInformacao(Missing {
                o_que: known(
                    self.missing,
                    &[
                        ("subject", "assunto"),
                        ("names", "nomes"),
                        ("too_many_names", "nomes_demais"),
                        ("period", "periodo"),
                    ],
                )?,
            }),
            "refusal" => Interpretation::NaoResponde(Refusal {
                motivo: known(
                    self.reason,
                    &[
                        ("judgment", "julgamento"),
                        ("group", "grupo"),
                        ("personal_data", "dados_pessoais"),
                        ("gender", "genero"),
                        ("other_subject", "outro_assunto"),
                    ],
                )?,
            }),
            kind => return Err(laravel::Error::msg(format!("unknown type in the questions: {kind}"))),
        })
    }
}

/// The same question with what the site would look up, so that two ways of saying it are equal.
#[derive(Debug, PartialEq, Eq)]
enum Normal {
    Answered(Query),
    /// It can't be answered, such as one about a year without data.
    Rejected(Interpretation),
}

fn normal(mut interpretation: Interpretation, timeline: &Timeline) -> Normal {
    match &mut interpretation {
        Interpretation::Ranking(input) => {
            if let Some(party) = &mut input.partido {
                *party = words(party).join(" ");
            }
        }
        Interpretation::Deputado(input) => input.nome = name(&input.nome),
        Interpretation::Comparar(input) => {
            for nome in &mut input.nomes {
                *nome = name(nome);
            }
        }
        Interpretation::Fornecedor(input) => {
            input.fornecedor = read_cnpj(&input.fornecedor).unwrap_or_else(|| words(&input.fornecedor).join(" "));
        }
        _ => {}
    }

    match validation::check(interpretation.clone(), timeline) {
        Ok(query) => Normal::Answered(with_defaults(query, timeline)),
        Err(_) => Normal::Rejected(interpretation),
    }
}

fn name(name: &str) -> String {
    let words = words(name);
    let titles = words.iter().take_while(|word| TITLES.contains(&word.as_str())).count();

    words[titles..].join(" ")
}

/// Fills what is missing with what the site uses. A supplier uses the last legislature that paid it,
/// and the questions only have one.
fn with_defaults(mut query: Query, timeline: &Timeline) -> Query {
    let default = timeline.default_period();
    match &mut query {
        Query::Ranking(query) => {
            let span: Span = *query.span.get_or_insert(default.into());
            // The share of some months doesn't exist, so the site uses the total...
            let is_share = !span.is_range() && query.expense.is_none();
            let measure = query.measure.unwrap_or(if is_share {
                Measure::QuotaShare
            } else {
                Measure::TotalUsed
            });
            query.measure = Some(if span.is_range() && measure == Measure::QuotaShare {
                Measure::TotalUsed
            } else {
                measure
            });
        }
        Query::Deputy { span, .. } | Query::Comparison { span, .. } | Query::Total { span, .. } => {
            span.get_or_insert(default.into());
        }
        Query::Supplier { period, .. } => {
            period.get_or_insert(Period::Legislature(default.legislature()));
        }
        // The answer only depends on the period around the months...
        Query::SupplierInMonths { months, .. } => *months = months.period().into(),
        _ => {}
    }

    query
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn case(id: u32) -> Case {
        cases().unwrap().into_iter().find(|case| case.id == id).unwrap()
    }

    fn is_right(id: u32, tool: &str, input: serde_json::Value) -> bool {
        let received = Interpretation::from_call(tool, input);

        case(id)
            .outcome(
                received.as_ref(),
                Duration::ZERO,
                &facts(String::new(), BTreeSet::new()),
            )
            .unwrap()
            .is_right
    }

    #[test]
    fn every_expected_answer_is_right_and_none_at_all_is_wrong() {
        let facts = facts(String::new(), BTreeSet::new());
        let cases = cases().unwrap();
        assert_eq!(cases.len(), 100);

        for case in cases {
            let expected = case.expected().unwrap();
            let right = case.outcome(Some(&expected), Duration::ZERO, &facts).unwrap();
            assert!(
                right.is_right && !right.made_up_a_name && !right.made_up_a_filter,
                "{case:?}"
            );
            assert!(!case.outcome(None, Duration::ZERO, &facts).unwrap().is_right);
        }
    }

    #[test]
    fn another_file_is_read_like_the_one_of_the_project() {
        assert_eq!(read_cases(QUESTIONS).unwrap().len(), 100);

        let right = r#"{"id": 1, "question": "quanto usaram?", "expected": {"type": "overall"}}"#;
        for (wrong, problem) in [
            ("{", "EOF while parsing an object"),
            (r#"{"id": 2, "question": "quanto?"}"#, "missing field `expected`"),
            (right, "the id 1 is repeated"),
            (
                r#"{"id": 2, "question": "a", "expected": {"type": "overall"}}"#,
                "this question can't be sent",
            ),
            (
                r#"{"id": 2, "question": "quanto?", "expected": {"type": "soma"}}"#,
                "unknown type in the questions: soma",
            ),
            (
                r#"{"id": 2, "question": "quanto?", "expected": {"type": "overall", "expense": "barcos"}}"#,
                "the site has no such answer of the type overall",
            ),
        ] {
            let error = read_cases(&format!("{right}\n\n{wrong}\n")).unwrap_err().to_string();

            assert_eq!(error, format!("Line 3 of the file: {problem}."));
        }
        assert!(read_cases("\n").is_err());
    }

    #[test]
    fn what_is_missing_counts_as_what_the_site_uses() {
        // "quem menos usou a cota em 2025?"
        assert!(is_right(4, "ranking", json!({"periodo": "2025", "sentido": "menor"})));
        assert!(!is_right(4, "ranking", json!({"periodo": "2025"})));
        assert!(!is_right(
            4,
            "ranking",
            json!({"periodo": "2025", "sentido": "menor", "medida": "total"})
        ));
        // The first one asks for months, whose measure is always the total.
        let months = json!({"de": "2025-03", "ate": "2025-07", "despesa": "passagens"});
        assert!(is_right(1, "ranking", months));
        // "quem mais gastou?" may also ask for the period.
        assert!(is_right(27, "falta_informacao", json!({"o_que": "periodo"})));
        assert!(is_right(27, "ranking", json!({"medida": "total", "periodo": "2025"})));
    }

    #[test]
    fn names_are_compared_without_titles_accents_and_capitals() {
        assert_eq!(name("Deputada Dra. Marina EXEMPLO"), "marina exemplo");
        let made_up = Interpretation::from_call("nao_responde", json!({"motivo": "julgamento"}));
        assert!(
            !case(74)
                .outcome(made_up.as_ref(), Duration::ZERO, &facts(String::new(), BTreeSet::new()))
                .unwrap()
                .made_up_a_name
        );
        let made_up = Interpretation::from_call("deputado", json!({"nome": "Fulano Inventado"}));
        let outcome = case(74)
            .outcome(made_up.as_ref(), Duration::ZERO, &facts(String::new(), BTreeSet::new()))
            .unwrap();
        assert!(outcome.made_up_a_name && !outcome.made_up_a_filter && !outcome.is_right);
        // "quem mais gastou em 2025"
        let made_up = Interpretation::from_call("ranking", json!({"periodo": "2025", "medida": "total", "uf": "AL"}));
        let outcome = case(2)
            .outcome(made_up.as_ref(), Duration::ZERO, &facts(String::new(), BTreeSet::new()))
            .unwrap();
        assert!(outcome.made_up_a_filter && !outcome.made_up_a_name && !outcome.is_right);
    }
}
