//! Asks the shared questions and writes the answer with fixed sentences. The numbers are used as they
//! come, already formatted: nothing is added up or rounded here.

use std::collections::HashSet;

use cota_core::card::{self, LESS_IS_NOT_BETTER, MORE_IS_NOT_WRONG, OVER_QUOTA};
use cota_core::ranking::{Direction, Measure};
use cota_core::supplier::{is_headquarters, readable, root};
use cota_core::timeline::{Month, Period, Span, Timeline};

use super::interpretation::Comparison;
use super::names::{Found, find, words};
use super::reply::{Kind, Link, Part, Reply, Row, Suggestion};
use super::validation::{Named, Query, RankingQuery, Rejection, settled};
use crate::services::questions::deputies::{CompareDeputies, Use, UseOfDeputy, compare, use_of_deputy};
use crate::services::questions::methodology::{ExplainSubject, explain};
use crate::services::questions::rankings::{AddEveryone, Position, RankDeputies, Ranked, TIES_LEFT_OUT, rank, total};
use crate::services::questions::suppliers::{SupplierInPeriod, SupplierUse, supplier as use_of_supplier};
use crate::services::questions::{Amount, Answer, Problem, Proof};
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, ExpenseFilter, MEASURES, span_parameters, url_with};
use crate::services::site::notes::{NO_SHARE_IN_RANGE, range_label, too_few_days};
use crate::services::site::people::{self, Listed, expenses_url, party_name, plain};
use crate::services::site::profile::Record;
use crate::services::site::sharing::Site;
use crate::services::site::states::{self, STATES};
use crate::services::site::supplier::{self, MIN_DEPUTIES, Searchable, read_cnpj};
use crate::services::site::version::Version;

const MAX_ROWS: usize = 5;

/// Why there is no reply with a result.
#[derive(Debug)]
pub enum Trouble {
    Rejected(Rejection),
    /// A shared question went wrong. Its text is for other AIs, so nobody else reads it.
    Failed(Problem),
}

impl From<Rejection> for Trouble {
    fn from(rejection: Rejection) -> Self {
        Self::Rejected(rejection)
    }
}

impl From<Problem> for Trouble {
    fn from(problem: Problem) -> Self {
        Self::Failed(problem)
    }
}

impl From<laravel::Error> for Trouble {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error.into())
    }
}

type Result<T> = std::result::Result<T, Trouble>;

/// The months of an answer, and the sentence that tells that they weren't asked for.
struct Months {
    asked: Span,
    /// Without the months that aren't settled.
    settled: Span,
    note: Option<String>,
}

/// Someone found by name, or the reply that asks who it is.
enum Person {
    Found(Listed),
    Unknown(Found<Listed>),
}

pub async fn answer(query: Query, expects_share: bool, version: &Version) -> Result<Reply> {
    let site = Answers {
        version,
        expects_share,
        timeline: version.timeline(),
    };

    match query {
        Query::Ranking(query) => site.ranking(query).await,
        Query::Deputy { person, span, expense } => site.deputy(person, span, expense).await,
        Query::Comparison { people, span, expense } => site.comparison(people, span, expense).await,
        Query::Total { span, expense } => site.total(span, expense).await,
        Query::Supplier { supplier, period } => site.supplier(supplier, period).await,
        Query::SupplierInMonths { supplier, months } => site.supplier_in_months(supplier, months).await,
        Query::Explanation(subject) => explanation(subject).await,
        Query::Missing(what) => Ok(Reply::missing(what)),
        Query::Refusal(reason) => Ok(Reply::refusal(reason)),
    }
}

struct Answers<'a> {
    version: &'a Version,
    /// Whether the visitor asked for a percentage, or has just seen one.
    expects_share: bool,
    timeline: Timeline,
}

impl Answers<'_> {
    async fn ranking(&self, query: RankingQuery) -> Result<Reply> {
        let months = self.months(query.span, self.timeline.default_period())?;
        let (measure, measure_note) = measure(&query, months.asked, self.expects_share);
        let party = match query.party.as_deref() {
            Some(party) => Some(self.party(party, months.settled).await?),
            None => None,
        };
        let query = RankingQuery {
            span: Some(months.asked),
            measure: Some(measure),
            party,
            ..query
        };
        let code = MEASURES.iter().find(|(.., other)| *other == measure);
        let direction = DIRECTIONS.iter().find(|(.., other)| *other == query.direction);
        let [periodo, de, ate] = fields(months.asked);
        let answer = rank(RankDeputies {
            periodo,
            de,
            ate,
            medida: code.map(|(code, ..)| (*code).into()),
            sentido: direction.map(|(code, ..)| (*code).into()),
            despesa: query.expense.map(|expense| expense.code.into()),
            uf: query.state.map(Into::into),
            partido: query.party.clone(),
            quantidade: Some(MAX_ROWS),
        })
        .await?;

        let ranked = &answer.resposta;
        let is_scoped = query.state.is_some() || query.party.is_some();
        let (rows, ties_note) = ranking_rows(ranked, measure, months.settled, query.expense);
        let mut notes: Vec<_> = [months.note.clone(), measure_note].into_iter().flatten().collect();
        if is_scoped && !ranked.deputados.is_empty() {
            notes.push("O lugar é entre os deputados de todo o país.".into());
        }
        notes.extend(ties_note);
        // The first one is in the headline even when the list doesn't fit...
        let shows_over_quota = measure == Measure::QuotaShare
            && ranked
                .deputados
                .iter()
                .take(rows.len().max(1))
                .any(|person| person.is_above_quota);
        let fairness = match query.direction {
            Direction::HighestUse => MORE_IS_NOT_WRONG,
            Direction::LowestUse => LESS_IS_NOT_BETTER,
        };
        let link = if ranked.first > 1 {
            format!("Ver os {} no ranking", ranked.first)
        } else {
            "Conferir no ranking".into()
        };

        Ok(Reply {
            kind: Kind::Answer,
            understood: Some(joined([
                query.expense.map(in_a_sentence),
                Some(self.label(months.asked)),
                query.state.and_then(states::name).map(Into::into),
                query.party.as_deref().map(in_the_party),
                Some(measured(measure, query.direction).into()),
            ])),
            headline: Some(self.ranking_headline(ranked, &query, measure, months.settled)),
            rows,
            links: links(&answer, |_| link.clone()),
            suggestions: self.after_ranking(&query, ranked),
            interpretation: Query::Ranking(query).interpretation(),
            notes: {
                // Already in the headline...
                let reason = too_few_days(&self.timeline, months.settled);
                let mut notes = self.notes(notes, answer, fairness, shows_over_quota);
                notes.retain(|note| Some(note) != reason.as_ref());
                notes
            },
            ..Reply::default()
        })
    }

    fn ranking_headline(&self, ranked: &Ranked, query: &RankingQuery, measure: Measure, span: Span) -> String {
        let place = match (query.state.and_then(states::inside), query.party.as_deref()) {
            (None, None) => String::new(),
            (Some(state), None) => format!("{state}, "),
            (None, Some(party)) => format!("{}, ", in_the_party(party)),
            (Some(state), Some(party)) => format!("{}, {state}, ", in_the_party(party)),
        };
        let with = with(query.expense);
        let during = self.during(span);
        let Some(first) = ranked.deputados.first() else {
            let nobody = capitalized(&format!("{place}ninguém entrou na comparação {during}."));

            return match too_few_days(&self.timeline, span) {
                Some(reason) => format!("{nobody} {reason}"),
                None => nobody,
            };
        };
        let value = value(first, measure);
        let most = match query.direction {
            Direction::HighestUse => "mais",
            Direction::LowestUse => "menos",
        };

        capitalized(&match (ranked.first, first.total.centavos, measure) {
            (2.., 0, _) => format!(
                "{place}{} deputados empataram: nenhum usou a cota{with} {during}.",
                ranked.first
            ),
            (2.., ..) => format!(
                "{place}{} deputados empataram como quem {most} usou a cota{with} {during}: {value} cada.",
                ranked.first
            ),
            (_, _, Measure::MonthlyAverage) => format!(
                "{place}{} foi quem {most} usou a cota{with} por mês no cargo {during}: {value}, em média.",
                first.nome
            ),
            _ => format!(
                "{place}{} foi quem {most} usou a cota{with} {during}: {value}.",
                first.nome
            ),
        })
    }

    fn after_ranking(&self, query: &RankingQuery, ranked: &Ranked) -> Vec<Suggestion> {
        let verb = if query.measure == Some(Measure::QuotaShare) {
            "usou a cota"
        } else {
            "gastou"
        };
        let (most, direction) = match query.direction {
            Direction::HighestUse => ("menos", Direction::LowestUse),
            Direction::LowestUse => ("mais", Direction::HighestUse),
        };
        let is_scoped = query.state.is_some() || query.party.is_some();
        let place = if is_scoped {
            suggestion(
                "E em todo o país?",
                &Query::Ranking(RankingQuery {
                    state: None,
                    party: None,
                    ..query.clone()
                }),
            )
        } else {
            // With a tie there is no first person whose state is worth a question...
            ranked
                .deputados
                .first()
                .filter(|_| ranked.first == 1)
                .and_then(|first| STATES.iter().find(|(_, name, _)| *name == first.estado))
                .and_then(|(code, _, of)| {
                    suggestion(
                        &format!("E só {of}?"),
                        &Query::Ranking(RankingQuery {
                            state: Some(code),
                            ..query.clone()
                        }),
                    )
                })
        };
        let opposite = suggestion(
            &format!("E quem {most} {verb}?"),
            &Query::Ranking(RankingQuery {
                direction,
                ..query.clone()
            }),
        );

        place.into_iter().chain(opposite).collect()
    }

    /// The party with the name the data have in these months.
    async fn party(&self, party: &str, span: Span) -> Result<String> {
        let wanted = plain(party);

        people::in_office(self.version, span)
            .await?
            .into_iter()
            .map(|person| person.party)
            .find(|party| plain(party) == wanted)
            .ok_or_else(|| {
                Rejection::Explained(
                    "Não encontrei esse partido entre os deputados desse período. Confira a sigla.".into(),
                )
                .into()
            })
    }

    async fn deputy(&self, person: Named, span: Option<Span>, expense: Option<ExpenseFilter>) -> Result<Reply> {
        let everyone = self.everyone().await?;
        let deputy = match self.person(&everyone, &person)? {
            Person::Found(deputy) => deputy,
            Person::Unknown(Found::None) => {
                let companies = self.companies_called(&person.name, span).await?;

                return Ok(companies.unwrap_or_else(|| nobody("esse nome")));
            }
            Person::Unknown(found) => {
                return Ok(who(found, None, |deputy| Query::Deputy {
                    person: chosen(deputy),
                    span,
                    expense,
                }));
            }
        };
        let default = match span {
            Some(_) => self.timeline.default_period(),
            None => Record::find(self.version, deputy.id)
                .await?
                .ok_or(Rejection::NotUnderstood)?
                .default_period(&self.timeline),
        };
        let months = self.months(span, default)?;
        let [periodo, de, ate] = fields(months.asked);
        let answer = use_of_deputy(UseOfDeputy {
            id: deputy.id,
            periodo,
            de,
            ate,
            despesa: expense.map(|expense| expense.code.into()),
        })
        .await?;

        let used = &answer.resposta;
        let shows_over_quota = is_over_quota_shown(used, expense, months.settled);
        let query = |span: Span, expense| Query::Deputy {
            person: chosen(&deputy),
            span: Some(span),
            expense,
        };
        let another_expense = match expense {
            Some(_) => suggestion("E com todas as despesas?", &query(months.asked, None)),
            None => suggestion(
                "E com passagens aéreas?",
                &query(months.asked, Some(EXPENSE_FILTERS[0])),
            ),
        };

        Ok(Reply {
            kind: Kind::Answer,
            understood: Some(joined([
                Some(used.deputado.nome.clone()),
                expense.map(in_a_sentence),
                Some(self.label(months.asked)),
            ])),
            headline: Some(deputy_headline(
                used,
                expense,
                months.settled,
                &self.during(months.settled),
            )),
            texts: vec![place_of(used)],
            parts: used
                .tipos_de_despesa
                .iter()
                .filter(|_| used.tipos_de_despesa.len() > 1)
                .map(|part| Part {
                    name: part.tipo.clone(),
                    value: amount(&part.total),
                    share: part.parte_do_total.clone(),
                })
                .collect(),
            // The second page only has the position...
            links: links(&answer, |proof| {
                if proof.tela.starts_with("Perfil") {
                    "Conferir no perfil".into()
                } else {
                    "Conferir nas despesas".into()
                }
            })
            .into_iter()
            .take(1)
            .collect(),
            suggestions: self
                .another_period(months.asked, |period| query(period.into(), expense))
                .into_iter()
                .chain(another_expense)
                .collect(),
            interpretation: query(months.asked, expense).interpretation(),
            notes: self.notes(self.notes_of_use(months), answer, MORE_IS_NOT_WRONG, shows_over_quota),
            ..Reply::default()
        })
    }

    async fn comparison(
        &self,
        mut people: Vec<Named>,
        span: Option<Span>,
        expense: Option<ExpenseFilter>,
    ) -> Result<Reply> {
        let everyone = self.everyone().await?;
        // One doubt at a time, keeping who was already found...
        for index in 0..people.len() {
            match self.person(&everyone, &people[index])? {
                Person::Found(deputy) => people[index] = chosen(&deputy),
                Person::Unknown(found) => {
                    let name = people[index].name.clone();

                    return Ok(who(found, Some(&name), |deputy| {
                        let mut people = people.clone();
                        people[index] = chosen(deputy);

                        Query::Comparison { people, span, expense }
                    }));
                }
            }
        }
        let mut ids = Vec::new();
        people.retain(|person| {
            let id = person.id.expect("everyone was found");
            let is_new = !ids.contains(&id);
            if is_new {
                ids.push(id);
            }

            is_new
        });
        if people.len() < 2 {
            return Ok(Reply::missing("nomes"));
        }

        let months = self.months(span, self.timeline.default_period())?;
        let [periodo, de, ate] = fields(months.asked);
        let answer = compare(CompareDeputies {
            ids,
            periodo,
            de,
            ate,
            despesa: expense.map(|expense| expense.code.into()),
        })
        .await?;

        let uses = &answer.resposta.deputados;
        let shows_over_quota = uses
            .iter()
            .any(|used| is_over_quota_shown(used, expense, months.settled));
        let names: Vec<_> = uses.iter().map(|used| used.deputado.nome.as_str()).collect();
        let query = |span: Span| Query::Comparison {
            people: people.clone(),
            span: Some(span),
            expense,
        };

        Ok(Reply {
            kind: Kind::Answer,
            understood: Some(joined([
                Some(listed(&names)),
                expense.map(in_a_sentence),
                Some(self.label(months.asked)),
            ])),
            headline: Some(format!(
                "Quanto cada pessoa usou da cota{} {}:",
                with(expense),
                self.during(months.settled)
            )),
            rows: uses
                .iter()
                .map(|used| Row {
                    position: None,
                    name: used.deputado.nome.clone(),
                    url: person_url(used.deputado.id, &used.deputado.nome, months.settled, expense),
                    detail: mandate(&used.deputado.partido, &used.deputado.estado),
                    value: used.total.as_ref().map_or_else(
                        || {
                            if used.dias_no_cargo == 0 {
                                "Fora do cargo".into()
                            } else {
                                "Sem despesas".into()
                            }
                        },
                        amount,
                    ),
                    value_detail: share(used, expense, months.settled).map(|share| format!("{share} da cota-base")),
                })
                .collect(),
            links: links(&answer, |proof| match proof.tela.strip_prefix("Despesas de ") {
                Some(name) => format!("Conferir as despesas de {name}"),
                None => "Conferir no comparador".into(),
            }),
            suggestions: self
                .another_period(months.asked, |period| query(period.into()))
                .into_iter()
                .collect(),
            interpretation: query(months.asked).interpretation(),
            notes: self.notes(
                self.notes_of_use(months),
                answer,
                &format!("{MORE_IS_NOT_WRONG} {LESS_IS_NOT_BETTER}"),
                shows_over_quota,
            ),
            ..Reply::default()
        })
    }

    async fn total(&self, span: Option<Span>, expense: Option<ExpenseFilter>) -> Result<Reply> {
        let months = self.months(span, self.timeline.default_period())?;
        let [periodo, de, ate] = fields(months.asked);
        let answer = total(AddEveryone {
            periodo,
            de,
            ate,
            despesa: expense.map(|expense| expense.code.into()),
        })
        .await?;

        let everyone = &answer.resposta;
        let query = |span: Span| Query::Total {
            span: Some(span),
            expense,
        };
        let who_most = suggestion(
            "E quem mais gastou?",
            &Query::Ranking(RankingQuery {
                span: Some(months.asked),
                measure: Some(Measure::TotalUsed),
                direction: Direction::HighestUse,
                expense,
                state: None,
                party: None,
            }),
        );

        Ok(Reply {
            kind: Kind::Answer,
            understood: Some(joined([
                Some("todos os deputados".into()),
                expense.map(in_a_sentence),
                Some(self.label(months.asked)),
            ])),
            headline: Some(format!(
                "Juntos, os deputados usaram {}{} {}.",
                amount(&everyone.total),
                with(expense),
                self.during(months.settled)
            )),
            parts: everyone
                .tipos_de_despesa
                .iter()
                .filter(|_| expense.is_none())
                .map(|kind| Part {
                    name: kind.tipo.clone(),
                    value: amount(&kind.total),
                    share: kind.parte_do_total.clone(),
                })
                .collect(),
            links: links(&answer, |_| "Conferir no ranking".into()),
            suggestions: self
                .another_period(months.asked, |period| query(period.into()))
                .into_iter()
                .chain(who_most)
                .collect(),
            interpretation: query(months.asked).interpretation(),
            notes: self.notes(months.note.into_iter().collect(), answer, MORE_IS_NOT_WRONG, false),
            ..Reply::default()
        })
    }

    async fn supplier(&self, text: String, period: Option<Period>) -> Result<Reply> {
        let cnpj = match read_cnpj(&text) {
            Some(cnpj) => cnpj,
            None => match self.company(&text, period).await? {
                Ok(cnpj) => cnpj,
                Err(reply) => return Ok(reply),
            },
        };
        let Some(found) = supplier::find(self.version, &cnpj).await? else {
            return Ok(Reply::message(format!(
                "Nenhum deputado pagou a uma empresa com esse CNPJ desde {}. Confira os números.",
                month(self.timeline.first)
            )));
        };
        let default = match period {
            Some(period) => period,
            None => found.default_period(self.version).await?,
        };
        let months = self.months(period.map(Into::into), default)?;
        let period = months.asked.period();
        let answer = use_of_supplier(SupplierInPeriod {
            cnpj: cnpj.clone(),
            periodo: Some(period.to_string()),
        })
        .await?;

        let used = &answer.resposta;
        let query = |period| Query::Supplier {
            supplier: cnpj.clone(),
            period: Some(period),
        };

        Ok(Reply {
            kind: Kind::Answer,
            understood: Some(joined([Some(used.nome.clone()), Some(self.label(months.asked))])),
            headline: Some(supplier_headline(used, &self.during(months.settled))),
            texts: payers_text(used).into_iter().collect(),
            rows: used
                .quem_mais_pagou
                .iter()
                .take(MAX_ROWS)
                .map(|payer| Row {
                    position: None,
                    name: payer.nome.clone(),
                    url: relative(&payer.comprovacao),
                    detail: mandate(&payer.partido, &payer.estado),
                    value: amount(&payer.total),
                    value_detail: payer.parte_do_total.as_ref().map(|part| format!("{part} do total")),
                })
                .collect(),
            links: links(&answer, |_| "Conferir na página da empresa".into()),
            suggestions: self.another_period(months.asked, query).into_iter().collect(),
            interpretation: query(period).interpretation(),
            notes: self.notes(months.note.into_iter().collect(), answer, "", false),
            ..Reply::default()
        })
    }

    /// The site has no months of a company, but the name may be of a person.
    async fn supplier_in_months(&self, text: String, months: Span) -> Result<Reply> {
        if read_cnpj(&text).is_none()
            && find(&self.companies().await?, &text, |company| &company.name) == Found::None
            && let Some(reply) = self.people_called(&text, Some(months)).await?
        {
            return Ok(reply);
        }

        Ok(months_of_a_supplier(text, months.period()))
    }

    /// The CNPJ of a company that other AIs also find by name, or the reply that asks which one it is.
    async fn company(&self, text: &str, period: Option<Period>) -> Result<std::result::Result<String, Reply>> {
        let span = period.map(Into::into);

        Ok(match find(&self.companies().await?, text, |company| &company.name) {
            Found::One(company) => Ok(company.cnpj),
            Found::Several(companies) => Err(Reply {
                headline: Some(which_company(&companies)),
                choices: company_choices(companies, span),
                ..Reply::default()
            }),
            Found::TooMany(companies) => Err(Reply::message(too_many_companies(&companies))),
            Found::None => Err(self.people_called(text, span).await?.unwrap_or_else(|| {
                Reply::message(format!(
                    "Não encontrei essa empresa. Pelo nome, só aparecem as que pelo menos {MIN_DEPUTIES} deputados \
                     pagaram em um mesmo mandato. Para as outras, escreva o CNPJ completo."
                ))
            })),
        })
    }

    /// Who the visitor may have meant with a name that no company has. Even a single one is only an
    /// option, because the question seemed to be about something else.
    async fn people_called(&self, text: &str, span: Option<Span>) -> Result<Option<Reply>> {
        let deputies = match find(&self.everyone().await?, text, |deputy| &deputy.name) {
            Found::None => return Ok(None),
            Found::One(deputy) => vec![deputy],
            Found::Several(deputies) => deputies,
            Found::TooMany(deputies) => {
                return Ok(Some(Reply::message(format!(
                    "Não encontrei uma empresa com esse nome, mas há {} pessoas com ele entre os deputados. Escreva o \
                     nome completo.",
                    deputies.len()
                ))));
            }
        };

        Ok(Some(Reply {
            headline: Some("Não encontrei uma empresa com esse nome. Você quis dizer:".into()),
            choices: people_choices(&deputies, |deputy| Query::Deputy {
                person: chosen(deputy),
                span,
                expense: None,
            }),
            ..Reply::default()
        }))
    }

    /// The same with the companies, for a name that no person has.
    async fn companies_called(&self, text: &str, span: Option<Span>) -> Result<Option<Reply>> {
        const NOBODY: &str = "Não encontrei uma pessoa com esse nome entre os deputados.";

        let companies = match find(&self.companies().await?, text, |company| &company.name) {
            Found::None => return Ok(None),
            Found::One(company) => vec![company],
            Found::Several(companies) => companies,
            Found::TooMany(companies) => {
                return Ok(Some(Reply::message(format!(
                    "{NOBODY} {}",
                    too_many_companies(&companies)
                ))));
            }
        };

        Ok(Some(Reply {
            headline: Some(format!("{NOBODY} Você quis dizer:")),
            choices: company_choices(companies, span),
            ..Reply::default()
        }))
    }

    /// The ones that can be found by name, from who more deputies paid.
    async fn companies(&self) -> Result<Vec<Searchable>> {
        let mut companies = supplier::searchable(self.version).await?;
        companies.sort_by_cached_key(|company| {
            (
                std::cmp::Reverse(company.deputies),
                plain(&company.name),
                company.cnpj.clone(),
            )
        });

        Ok(companies)
    }

    async fn everyone(&self) -> Result<Vec<Listed>> {
        let mut everyone = people::everyone(self.version).await?;
        everyone.sort_by_cached_key(|deputy| (plain(&deputy.name), deputy.id));

        Ok(everyone)
    }

    fn person(&self, everyone: &[Listed], person: &Named) -> Result<Person> {
        if let Some(id) = person.id {
            return everyone
                .iter()
                .find(|deputy| deputy.id == id)
                .cloned()
                .map(Person::Found)
                .ok_or(Rejection::NotUnderstood.into());
        }

        Ok(match find(everyone, &person.name, |deputy| &deputy.name) {
            Found::One(deputy) => Person::Found(deputy),
            found => Person::Unknown(found),
        })
    }

    fn months(&self, span: Option<Span>, default: Period) -> Result<Months> {
        let asked = settled(&self.timeline, span.unwrap_or(default.into()))?;
        let note = span
            .is_none()
            .then(|| format!("Você não disse o período, então usei {}.", self.named(asked)));

        Ok(Months {
            asked,
            settled: self.timeline.only_settled(asked),
            note,
        })
    }

    /// Such as `2025`, `mandato de 2023 a 2027` or `março a julho de 2025`.
    fn label(&self, span: Span) -> String {
        match span {
            Span::Period(Period::Year(year)) => year.to_string(),
            Span::Period(legislature) => mandate_years(legislature),
            Span::Months(..) => range_label(&self.timeline, span),
        }
    }

    fn named(&self, span: Span) -> String {
        let label = self.label(span);

        if matches!(span, Span::Period(Period::Legislature(_))) {
            format!("o {label}")
        } else {
            label
        }
    }

    /// The same, after a verb. A year that isn't complete says which of its months count.
    fn during(&self, span: Span) -> String {
        let is_closed = self.timeline.is_closed(span);
        match (span, self.timeline.settled(span)) {
            (Span::Period(period @ Period::Legislature(_)), _) => format!("no {}", mandate_years(period)),
            (Span::Period(Period::Year(year)), _) if is_closed => format!("em {year}"),
            (_, Some((first, last))) if first == last => format!("em {}", card::months_text(first, last)),
            (_, Some((first, last))) => format!("de {}", card::months_text(first, last)),
            (_, None) => format!("em {}", self.label(span)),
        }
    }

    /// From a year or some of its months to the whole legislature, or from it to the last closed year.
    fn another_period(&self, span: Span, query: impl Fn(Period) -> Query) -> Option<Suggestion> {
        let default = self.timeline.default_period();
        match span {
            Span::Period(period @ Period::Legislature(_)) => {
                let year = default.is_year() && default.legislature() == period.legislature();

                year.then(|| suggestion(&format!("E em {default}?"), &query(default)))?
            }
            _ => suggestion("E no mandato inteiro?", &query(Period::Legislature(span.legislature()))),
        }
    }

    /// The first notes of an answer about people, which has percentages except in some months.
    fn notes_of_use(&self, months: Months) -> Vec<String> {
        let no_share = (self.expects_share && months.asked.is_range()).then(|| NO_SHARE_IN_RANGE.into());

        months.note.into_iter().chain(no_share).collect()
    }

    /// What has to be said with the numbers: the choices the site made, the warnings that fit the
    /// question, and the source.
    fn notes<T>(
        &self,
        mut notes: Vec<String>,
        answer: Answer<T>,
        fairness: &str,
        shows_over_quota: bool,
    ) -> Vec<String> {
        let both = format!("{MORE_IS_NOT_WRONG} {LESS_IS_NOT_BETTER}");
        notes.extend(
            answer
                .avisos
                .into_iter()
                .filter(|text| shows_over_quota || text != OVER_QUOTA)
                .filter(|text| text != NO_SHARE_IN_RANGE && !text.starts_with(TIES_LEFT_OUT))
                .map(|text| {
                    if text == both {
                        fairness.to_owned()
                    } else {
                        with_joined_money(&text)
                    }
                }),
        );
        notes.extend(answer.periodo.and_then(|months| months.observacao));
        notes.push(format!(
            "Dados Abertos da Câmara, verificados em {}.",
            answer.verificado_em
        ));

        notes
    }
}

/// The measure of a ranking, and why it isn't what was asked for. Some months have no percentage, which
/// is only worth explaining to who expects one.
fn measure(query: &RankingQuery, span: Span, expects_share: bool) -> (Measure, Option<String>) {
    match query.measure {
        Some(Measure::MonthlyAverage) => (Measure::MonthlyAverage, None),
        _ if span.is_range() => (
            Measure::TotalUsed,
            expects_share.then(|| format!("{NO_SHARE_IN_RANGE} Por isso, usei o total em reais.")),
        ),
        Some(measure) => (measure, None),
        None if query.expense.is_some() => (
            Measure::TotalUsed,
            Some("Você não disse a medida, então usei o total em reais.".into()),
        ),
        None => (
            Measure::QuotaShare,
            Some("Você não disse a medida, então usei o percentual, que considera a cota de cada estado.".into()),
        ),
    }
}

/// Up to five people. Whoever shares a position that doesn't fit whole stays out, and that is said.
fn ranking_rows(
    ranked: &Ranked,
    measure: Measure,
    span: Span,
    expense: Option<ExpenseFilter>,
) -> (Vec<Row>, Option<String>) {
    let people = &ranked.deputados;
    if ranked.first > MAX_ROWS {
        return (Vec::new(), None);
    }
    let (end, note) = match people.get(MAX_ROWS) {
        Some(next) => {
            let position = next.posicao;
            let end = people.partition_point(|person| person.posicao < position);

            (
                end,
                Some(format!(
                    "Há mais deputados empatados na {position}ª posição. O ranking mostra todos."
                )),
            )
        }
        None => (people.len(), None),
    };
    let rows = people[..end]
        .iter()
        .map(|person| Row {
            position: Some(person.posicao),
            name: person.nome.clone(),
            url: person_url(person.id, &person.nome, span, expense),
            detail: mandate(&person.partido, &person.estado),
            value: match measure {
                Measure::QuotaShare => person.percentual_da_cota_base.clone().unwrap_or_default(),
                _ => value(person, measure),
            },
            value_detail: None,
        })
        .collect();

    (rows, note)
}

fn value(person: &Position, measure: Measure) -> String {
    match (measure, &person.percentual_da_cota_base) {
        (Measure::QuotaShare, Some(share)) => format!("{share} da cota-base"),
        (Measure::MonthlyAverage, _) => amount(&person.media_por_mes_no_cargo),
        _ => amount(&person.total),
    }
}

fn deputy_headline(used: &Use, expense: Option<ExpenseFilter>, span: Span, during: &str) -> String {
    let (name, with) = (&used.deputado.nome, with(expense));
    match &used.total {
        None => format!("{name} não tem despesas{with} {during}."),
        Some(total) if total.centavos == 0 => format!("{name} não usou a cota{with} {during}."),
        Some(total) => {
            let share = share(used, expense, span).map_or_else(String::new, |share| {
                let state = states::of(&used.deputado.uf).unwrap_or_default();

                format!(", ou {share} da cota-base {state}")
            });

            format!("{name} usou {}{with} {during}{share}.", amount(total))
        }
    }
}

/// Only for a whole period with every expense, as in the deputy's page.
fn share(used: &Use, expense: Option<ExpenseFilter>, span: Span) -> Option<String> {
    used.percentual_da_cota_base
        .clone()
        .filter(|_| expense.is_none() && !span.is_range())
}

fn is_over_quota_shown(used: &Use, expense: Option<ExpenseFilter>, span: Span) -> bool {
    used.is_above_quota && share(used, expense, span).is_some()
}

/// The party, the state and the position.
fn place_of(used: &Use) -> String {
    let mandate = mandate(&used.deputado.partido, &used.deputado.estado);

    match used.posicao {
        Some(position) => format!(
            "{mandate}. {position}º lugar entre {} deputados, do maior para o menor {}.",
            used.deputados_comparados, used.posicao_medida_por
        ),
        None => format!("{mandate}."),
    }
}

fn supplier_headline(used: &SupplierUse, during: &str) -> String {
    match &used.total_recebido {
        Some(total) => format!("{} recebeu {} da cota {during}.", used.nome, amount(total)),
        None => format!("{} não recebeu da cota {during}.", used.nome),
    }
}

fn is_one_company(companies: &[Searchable]) -> bool {
    companies
        .windows(2)
        .all(|pair| root(&pair[0].cnpj) == root(&pair[1].cnpj))
}

/// The same company may have been paid through several of its units.
fn which_company(companies: &[Searchable]) -> String {
    let count = companies.len();
    if is_one_company(companies) {
        format!("Há {count} CNPJs com esse nome. Qual deles?")
    } else {
        format!("Há {count} empresas com esse nome. Qual delas?")
    }
}

fn too_many_companies(companies: &[Searchable]) -> String {
    let count = companies.len();

    // More of the name wouldn't tell the units of a company apart...
    if is_one_company(companies) {
        format!("Há {count} CNPJs com esse nome. Escreva o CNPJ completo.")
    } else {
        format!("Há {count} empresas com esse nome. Escreva mais do nome, ou o CNPJ.")
    }
}

fn company_choices(companies: Vec<Searchable>, span: Option<Span>) -> Vec<Suggestion> {
    companies
        .into_iter()
        .filter_map(|company| {
            let unit = if is_headquarters(&company.cnpj) {
                "matriz"
            } else {
                "filial"
            };
            let detail = readable(&company.cnpj).map(|cnpj| format!("CNPJ {cnpj}, {unit}"));

            Some(Suggestion {
                question: company.name,
                detail,
                interpretation: Query::supplier(company.cnpj, span).interpretation()?,
            })
        })
        .collect()
}

fn people_choices(deputies: &[Listed], query: impl Fn(&Listed) -> Query) -> Vec<Suggestion> {
    deputies
        .iter()
        .filter_map(|deputy| {
            Some(Suggestion {
                question: deputy.name.clone(),
                detail: Some(mandate(&deputy.party, states::name(&deputy.state).unwrap_or_default())),
                interpretation: query(deputy).interpretation()?,
            })
        })
        .collect()
}

fn payers_text(used: &SupplierUse) -> Option<String> {
    match used.deputados_que_pagaram {
        0 => None,
        1 => Some("Só 1 deputado pagou a essa empresa:".into()),
        count if count > MAX_ROWS => Some(format!(
            "{count} deputados pagaram a essa empresa. Os que mais pagaram:"
        )),
        count => Some(format!("{count} deputados pagaram a essa empresa:")),
    }
}

fn months_of_a_supplier(supplier: String, around: Period) -> Reply {
    let when = match around {
        Period::Year(year) => format!("E em {year}?"),
        Period::Legislature(_) => "E no mandato inteiro?".into(),
    };

    Reply {
        suggestions: suggestion(
            &when,
            &Query::Supplier {
                supplier,
                period: Some(around),
            },
        )
        .into_iter()
        .collect(),
        ..Reply::message("O que uma empresa recebeu só pode ser visto por ano ou por mandato, e não por meses.")
    }
}

async fn explanation(subject: &'static str) -> Result<Reply> {
    let answer = explain(ExplainSubject {
        assunto: subject.into(),
    })
    .await?;

    Ok(Reply {
        kind: Kind::Answer,
        links: links(&answer, |_| "Ler na metodologia".into()),
        texts: answer.resposta.textos,
        ..Reply::default()
    })
}

/// Asks who a name belongs to. In a comparison, it says which of the names it is about.
fn who(found: Found<Listed>, name: Option<&str>, query: impl Fn(&Listed) -> Query) -> Reply {
    let called = name.map_or_else(|| "esse nome".into(), |name| format!("o nome “{name}”"));

    match found {
        Found::Several(deputies) => Reply {
            headline: Some(format!("Há {} pessoas com {called}. Qual delas?", deputies.len())),
            choices: people_choices(&deputies, query),
            ..Reply::default()
        },
        Found::TooMany(deputies) => Reply::message(format!(
            "Há {} pessoas com {called}. Escreva o nome completo.",
            deputies.len()
        )),
        Found::None | Found::One(_) => nobody(&called),
    }
}

fn nobody(called: &str) -> Reply {
    Reply::message(format!(
        "Não encontrei {called} entre os deputados desde fevereiro de 2023. Confira a grafia."
    ))
}

/// Whether a comparison only has parties and states, which the site doesn't compare. Who was already
/// chosen is a person, whatever the name.
pub async fn compares_groups(input: &Comparison, version: &Version) -> laravel::Result<bool> {
    if input.nomes.is_empty() || input.ids.iter().any(Option::is_some) {
        return Ok(false);
    }
    let same = |text: &str| words(text).concat();
    let mut groups: HashSet<_> = STATES
        .iter()
        .flat_map(|(code, name, _)| [same(code), same(name)])
        .collect();
    let parties = people::parties(version).await?;
    let everyone = people::everyone(version).await?;
    groups.extend(
        parties
            .iter()
            .chain(everyone.iter().map(|deputy| &deputy.party))
            .map(|party| same(party)),
    );

    Ok(input.nomes.iter().all(|name| groups.contains(&same(name))))
}

fn chosen(deputy: &Listed) -> Named {
    Named {
        name: deputy.name.clone(),
        id: Some(deputy.id),
    }
}

pub(super) fn suggestion(question: &str, query: &Query) -> Option<Suggestion> {
    Some(Suggestion {
        question: question.into(),
        detail: None,
        interpretation: query.interpretation()?,
    })
}

fn fields(span: Span) -> [Option<String>; 3] {
    span_parameters(span).map(|(_, value)| value)
}

/// The page with the number: the profile of a period, or the expenses of some months.
fn person_url(id: i32, name: &str, span: Span, expense: Option<ExpenseFilter>) -> String {
    let path = people::path(id, name);

    match span {
        Span::Period(period) => url_with(&path, [("periodo", Some(period.to_string()))]),
        Span::Months(..) => expenses_url(&path, span, expense, 1),
    }
}

fn links<T>(answer: &Answer<T>, label: impl Fn(&Proof) -> String) -> Vec<Link> {
    answer
        .comprovacao
        .iter()
        .map(|proof| Link {
            label: label(proof),
            url: relative(&proof.url),
        })
        .collect()
}

/// The answers for other AIs have whole addresses. Here they stay in the site.
fn relative(url: &str) -> String {
    url.strip_prefix(&Site::current().absolute("")).unwrap_or(url).into()
}

/// With a space that doesn't break between the symbol and the number.
fn amount(amount: &Amount) -> String {
    with_joined_money(&amount.texto)
}

fn with_joined_money(text: &str) -> String {
    text.replace("R$ ", "R$\u{a0}")
}

fn with(expense: Option<ExpenseFilter>) -> String {
    expense.map_or_else(String::new, |expense| format!(" com {}", in_a_sentence(expense)))
}

fn in_a_sentence(expense: ExpenseFilter) -> String {
    let mut letters = expense.label.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn measured(measure: Measure, direction: Direction) -> &'static str {
    match (measure, direction) {
        (Measure::QuotaShare, Direction::HighestUse) => "maior percentual da cota-base",
        (Measure::QuotaShare, Direction::LowestUse) => "menor percentual da cota-base",
        (Measure::TotalUsed, Direction::HighestUse) => "maior total",
        (Measure::TotalUsed, Direction::LowestUse) => "menor total",
        (Measure::MonthlyAverage, Direction::HighestUse) => "maior média por mês no cargo",
        (Measure::MonthlyAverage, Direction::LowestUse) => "menor média por mês no cargo",
    }
}

fn in_the_party(party: &str) -> String {
    if party_name(party) == party {
        format!("no partido {party}")
    } else {
        "sem partido".into()
    }
}

fn mandate(party: &str, state: &str) -> String {
    format!("{}, {state}", party_name(party))
}

fn mandate_years(legislature: Period) -> String {
    let ((first, _), (last, _)) = legislature.months();

    format!("mandato de {first} a {last}")
}

fn month(month: Month) -> String {
    card::months_text(month, month)
}

/// Such as `Ana, Bruno e Carla`.
fn listed(names: &[&str]) -> String {
    match names {
        [first @ .., last] if !first.is_empty() => format!("{} e {last}", first.join(", ")),
        _ => names.concat(),
    }
}

fn joined<const N: usize>(parts: [Option<String>; N]) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}
