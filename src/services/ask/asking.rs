//! From what the visitor sent to the reply: the limits, the AI and the record of the question. Whatever
//! goes wrong becomes a reply, and only what kind of problem it was is logged.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use laravel::cache;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::civil::Date;
use tokio::sync::Semaphore;
use tokio::time::timeout;

use super::api::{self, Failure, Usage};
use super::interpretation::Interpretation;
use super::prompt::{self, Facts};
use super::question::{Question, Unsent};
use super::reply::Reply;
use super::usage::{self, Event};
use super::{budget, not_understood, reply_to, validation};
use crate::config::ask::Ask;
use crate::services::registry::content::date;
use crate::services::site::people;
use crate::services::site::version::{self, Version};
use crate::support::secret_code;

const PER_MINUTE: u32 = 60;
const WITH_AI_PER_MINUTE: u32 = 5;
const WITH_AI_PER_DAY: u32 = 30;
/// Calls to the AI at the same time, in each server.
const CALLS: usize = 4;
const LONGEST_WAIT: Duration = Duration::from_secs(3);
/// Of the site's own part, after the AI.
const LONGEST_ANSWER: Duration = Duration::from_secs(5);
/// More than everything above and the AI together, and less than the 20 seconds of the hosting.
pub const LONGEST_REQUEST: Duration = Duration::from_secs(19);

static PLACES: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(CALLS));

/// What the visitor sent.
#[derive(Clone, Debug)]
pub enum Asked {
    /// A question that the AI has to interpret.
    Written(String),
    /// An example, a continuation or a choice, which is already interpreted.
    Ready(Interpretation),
}

/// What is known of a question when it ends.
struct Ending {
    reply: Reply,
    tool: Option<&'static str>,
    usage: Usage,
    waited: Duration,
}

impl From<Reply> for Ending {
    fn from(reply: Reply) -> Self {
        Self {
            reply,
            tool: None,
            usage: Usage::default(),
            waited: Duration::ZERO,
        }
    }
}

/// The reply to a visitor of this network.
pub async fn ask(asked: Asked, previous: Option<Interpretation>, network: &str) -> Reply {
    let today = version::today();
    let ending = match limited(network, today).await {
        // Not even recorded, so that asking too much costs the site as little as it can...
        Ok(true) => return Reply::limited(),
        Ok(false) => answer(asked, previous, network, today).await,
        Err(error) => Err(error),
    };
    let ending = ending.unwrap_or_else(|_| {
        // The error could quote the question...
        tracing::error!("a question of the visitor failed before its answer");

        Reply::unavailable().into()
    });

    let event = Event {
        tool: ending.tool,
        outcome: ending.reply.kind,
        usage: ending.usage,
        waited: ending.waited.as_millis() as i64,
    };
    if usage::record(today, event).await.is_err() {
        tracing::error!("a question of the visitor wasn't recorded");
    }

    ending.reply
}

async fn limited(network: &str, today: Date) -> laravel::Result<bool> {
    let key = format!("ask:all:{}", visitor(network, today)?);

    Ok(rate_limit::attempt(&key, Limit::per_minute(PER_MINUTE)).await?.is_err())
}

/// The code of a visitor, which changes every day so that nobody is followed from one to the next.
fn visitor(network: &str, today: Date) -> laravel::Result<String> {
    secret_code(&format!("ask|{today}|{network}"))
}

async fn answer(asked: Asked, previous: Option<Interpretation>, network: &str, today: Date) -> laravel::Result<Ending> {
    let Some(version) = version::current().await? else {
        return Ok(Reply::unavailable().into());
    };
    let timeline = version.timeline();
    let previous = validation::previous(previous, &timeline);
    let had_share = previous.as_ref().is_some_and(Interpretation::has_share);

    let (ending, expects_share) = match asked {
        Asked::Ready(interpretation) => {
            return Ok(Ending {
                tool: Some(interpretation.kind()),
                ..Ending::from(consult(interpretation, had_share, &version).await)
            });
        }
        Asked::Written(text) => match Question::read(&text) {
            Err(Unsent::Length) => return Ok(not_understood(&timeline).into()),
            Err(Unsent::PersonalData) => return Ok(Reply::unsent().into()),
            Ok(question) => {
                let interpreted = interpret(&question, previous.as_ref(), network, today, &version).await?;

                (interpreted, had_share || question.asks_for_share())
            }
        },
    };

    Ok(match ending {
        Interpreted::Known(interpretation, usage, waited) => Ending {
            tool: Some(interpretation.kind()),
            reply: consult(interpretation, expects_share, &version).await,
            usage,
            waited,
        },
        Interpreted::Unknown(usage, waited) => Ending {
            reply: not_understood(&timeline),
            tool: None,
            usage,
            waited,
        },
        Interpreted::Limited => Reply::limited().into(),
        Interpreted::Unavailable(waited) => Ending {
            waited,
            ..Ending::from(Reply::unavailable())
        },
    })
}

async fn consult(interpretation: Interpretation, expects_share: bool, version: &Version) -> Reply {
    let tool = interpretation.kind();

    timeout(LONGEST_ANSWER, reply_to(interpretation, expects_share, version))
        .await
        .unwrap_or_else(|_| {
            tracing::error!(tool, "a question of the visitor took too long inside of the site");

            Reply::unavailable()
        })
}

enum Interpreted {
    Known(Interpretation, Usage, Duration),
    Unknown(Usage, Duration),
    Limited,
    Unavailable(Duration),
}

/// Reads a question with the AI, or with what it said of the same one in the last day.
async fn interpret(
    question: &Question,
    previous: Option<&Interpretation>,
    network: &str,
    today: Date,
    version: &Version,
) -> laravel::Result<Interpreted> {
    const NOTHING: Interpreted = Interpreted::Unavailable(Duration::ZERO);

    let settings = laravel::config();
    let config = settings.section::<Ask>();
    let Some(key) = config.key() else {
        return Ok(NOTHING);
    };
    let timeline = version.timeline();
    let facts = Facts {
        site: settings.app.name.clone(),
        today: date(today),
        timeline,
        parties: people::parties(version).await?,
    };
    let request = prompt::request(&config.model, &facts, question, previous);

    // The request has everything the interpretation depends on, and the code can't be turned back into
    // it...
    let body = request.to_string();
    let same = format!("ask:interpretation:{}", secret_code(&body)?);
    if let Some(interpretation) = cache::get::<Interpretation>(&same).await? {
        return Ok(Interpreted::Known(interpretation, Usage::default(), Duration::ZERO));
    }

    let visitor = visitor(network, today)?;
    for (name, limit) in [
        ("minute", Limit::per_minute(WITH_AI_PER_MINUTE)),
        ("day", Limit::per_day(WITH_AI_PER_DAY)),
    ] {
        if rate_limit::attempt(&format!("ask:{name}:{visitor}"), limit)
            .await?
            .is_err()
        {
            return Ok(Interpreted::Limited);
        }
    }
    let Ok(place) = timeout(LONGEST_WAIT, PLACES.acquire()).await else {
        tracing::warn!("a question found every call to the AI taken");
        return Ok(NOTHING);
    };
    let Some(reservation) = budget::reserve(config, today, budget::worst_cost(config, body.len())).await? else {
        tracing::warn!("the limit of questions of the day or the budget of the month was reached");
        return Ok(NOTHING);
    };

    let start = Instant::now();
    let reading = api::read(key, &request).await;
    let waited = start.elapsed();
    drop(place);

    let used = match &reading {
        Ok(reading) => Some(budget::cost(config, reading.usage)),
        // Only an answer with an error says that nothing was charged...
        Err(Failure::Refused { .. }) => Some(0),
        Err(_) => None,
    };
    if let Some(used) = used {
        reservation.settle(used).await?;
    }
    let reading = match reading {
        Ok(reading) => reading,
        Err(failure) => {
            failure.log();
            return Ok(Interpreted::Unavailable(waited));
        }
    };

    let understood = reading.interpretation.filter(|interpretation| {
        validation::is_grounded(interpretation, question, previous)
            && validation::check(interpretation.clone(), &facts.timeline) != Err(validation::Rejection::NotUnderstood)
    });
    let Some(interpretation) = understood else {
        return Ok(Interpreted::Unknown(reading.usage, waited));
    };
    if cache::put(&same, &interpretation, 1.day()).await.is_err() {
        tracing::error!("an interpretation wasn't stored");
    }

    Ok(Interpreted::Known(interpretation, reading.usage, waited))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hosting cuts any request that takes longer, and the visitor would get its error page.
    const HOSTING_LIMIT: Duration = Duration::from_secs(20);

    #[test]
    fn every_wait_fits_in_the_time_of_a_request() {
        assert!(LONGEST_WAIT + api::LONGEST_CALL + LONGEST_ANSWER <= LONGEST_REQUEST);
        assert!(LONGEST_REQUEST < HOSTING_LIMIT);
    }
}
