//! The questions in Portuguese. An AI only chooses which question of [`super::questions`] was asked:
//! no number, name or sentence of an answer comes from it.

pub mod answer;
pub mod api;
pub mod asking;
pub mod budget;
pub mod evaluation;
pub mod interpretation;
pub mod names;
pub mod personal_data;
pub mod prompt;
pub mod question;
pub mod reply;
pub mod tools;
pub mod usage;
pub mod validation;

use answer::{Trouble, suggestion};
use cota_core::ranking::{Direction, Measure};
use cota_core::timeline::{Period, Timeline};
use interpretation::Interpretation;
use reply::{Reply, Suggestion};
use validation::{Query, RankingQuery, Rejection};

use super::questions::Problem;
use super::site::filters::EXPENSE_FILTERS;
use super::site::version::Version;

/// How many examples follow a question that wasn't understood.
const EXAMPLES_AFTER_DOUBT: usize = 2;

/// Answers what the AI or the browser says was asked. Who expects a percentage, because of the question
/// or of the answer before it, is told why some months have none.
pub async fn reply_to(interpretation: Interpretation, expects_share: bool, version: &Version) -> Reply {
    let timeline = version.timeline();
    let tool = interpretation.kind();
    // Before the rest, because no period or number of names would make it a comparison of people...
    if let Interpretation::Comparar(input) = &interpretation {
        match answer::compares_groups(input, version).await {
            Ok(true) => return Reply::refusal("grupo"),
            Ok(false) => {}
            Err(_) => {
                tracing::error!(tool, "a question of the visitor failed inside of the site");
                return Reply::unavailable();
            }
        }
    }
    let reply = match validation::check(interpretation, &timeline) {
        Ok(query) => answer::answer(query, expects_share, version).await,
        Err(rejection) => Err(rejection.into()),
    };

    match reply {
        Ok(reply) => reply,
        Err(Trouble::Rejected(rejection)) => rejected(rejection, &timeline),
        // Only what kind of problem it was is logged: its text could have a name from the question...
        Err(Trouble::Failed(Problem::Question(_))) => {
            tracing::error!(
                tool,
                "a question of the visitor got an explanation written for other AIs"
            );
            rejected(Rejection::NotUnderstood, &timeline)
        }
        Err(Trouble::Failed(Problem::Internal(_))) => {
            tracing::error!(tool, "a question of the visitor failed inside of the site");
            Reply::unavailable()
        }
    }
}

fn rejected(rejection: Rejection, timeline: &Timeline) -> Reply {
    match rejection {
        Rejection::NotUnderstood => not_understood(timeline),
        Rejection::OutOfPeriod => {
            let mut years: Vec<_> = timeline
                .legislatures()
                .into_iter()
                .flat_map(|number| timeline.years(number))
                .map(|year| year.to_string())
                .collect();
            let last = years.pop().unwrap_or_default();
            let years = if years.is_empty() {
                last
            } else {
                format!("{} ou {last}", years.join(", "))
            };

            Reply::message(format!(
                "O site só tem dados a partir de fevereiro de 2023. Você pode perguntar sobre {years}."
            ))
        }
        Rejection::Explained(text) => Reply::message(text),
    }
}

fn not_understood(timeline: &Timeline) -> Reply {
    Reply::not_understood(examples(timeline).into_iter().take(EXAMPLES_AFTER_DOUBT).collect())
}

/// The questions to start with, about months that the site has.
pub fn examples(timeline: &Timeline) -> Vec<Suggestion> {
    let closed = timeline.default_period();
    let current = Period::Year(timeline.current.0);
    let newest = if timeline.has(current) && timeline.settled(current).is_some() {
        current
    } else {
        closed
    };
    let legislature = Period::Legislature(closed.legislature());
    let ranking = |span: Period, measure, direction, expense| {
        Query::Ranking(RankingQuery {
            span: Some(span.into()),
            measure: Some(measure),
            direction,
            expense,
            state: None,
            party: None,
        })
    };

    [
        suggestion(
            &format!("Quem mais gastou com passagens aéreas em {closed}?"),
            &ranking(
                closed,
                Measure::TotalUsed,
                Direction::HighestUse,
                Some(EXPENSE_FILTERS[0]),
            ),
        ),
        suggestion(
            &format!("Quanto todos os deputados usaram em {newest}?"),
            &Query::Total {
                span: Some(newest.into()),
                expense: None,
            },
        ),
        suggestion(
            "Quem menos usou a cota no mandato?",
            &ranking(legislature, Measure::QuotaShare, Direction::LowestUse, None),
        ),
        suggestion("O que é a cota-base?", &Query::Explanation("cota-base")),
    ]
    .into_iter()
    .flatten()
    .collect()
}
