use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use laravel::console::{Console, command};

use super::questions_usage::dollars;
use crate::config::ask::Ask;
use crate::services::ask::api::{self, Failure, LONGEST_CALL, Usage};
use crate::services::ask::budget::{self, CENT, month_of};
use crate::services::ask::evaluation::{Case, Outcome, cases, facts, read_cases};
use crate::services::ask::prompt::{self, Facts};
use crate::services::ask::question::Question;
use crate::services::site::{people, version};

/// The first call in 24 hours prepares the tools, and its time is measured even when it is long.
const LONGEST_FIRST_CALL: Duration = Duration::from_secs(60);
/// Only to estimate: a token of these requests has about three bytes, and a call has less than this.
const BYTES_OF_A_TOKEN: i64 = 3;
const TOKENS_OF_A_CALL: i64 = 200;
/// What it takes to open the questions to the public, in each round.
const RIGHT_ENOUGH: usize = 95;
const FAST_ENOUGH: Duration = Duration::from_secs(2);
const CHEAP_ENOUGH: i64 = 100 * CENT;

/// Ask the real AI the 100 questions of the project and compare what it understands. Costs money.
#[command("questions:evaluate")]
pub async fn questions_evaluate(
    /// How many times to ask everything.
    #[arg(long, default_value_t = 1)]
    rounds: usize,
    /// Only these questions, such as 1,24,30.
    #[arg(long)]
    only: Option<String>,
    /// Another file of questions in the same format, instead of the ones of the project.
    #[arg(long)]
    file: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let all = match &file {
        Some(path) => read_cases(
            &std::fs::read_to_string(path)
                .map_err(|error| laravel::Error::msg(format!("Can't read the file: {error}.")))?,
        )?,
        None => cases()?,
    };
    let count = all.len();
    let cases = chosen(all, only.as_deref())?;
    let settings = laravel::config();
    let config = settings.section::<Ask>();
    let key = config
        .key()
        .ok_or_else(|| laravel::Error::msg("ANTHROPIC_API_KEY is not set."))?;
    let today = version::today();
    let facts = facts(settings.app.name.clone(), parties().await?);
    let requests = cases
        .iter()
        .map(|case| request(&config.model, case, &facts))
        .collect::<laravel::Result<Vec<_>>>()?;

    let estimate: i64 = requests
        .iter()
        .map(|request| {
            let usage = Usage {
                input_tokens: request.to_string().len() as i64 / BYTES_OF_A_TOKEN,
                output_tokens: TOKENS_OF_A_CALL,
            };

            budget::cost(config, usage)
        })
        .sum::<i64>()
        * rounds as i64;
    let spent = budget::spent(&month_of(today)).await?.cost;
    let limit = config.monthly_budget_cents * CENT;
    console.line(format!(
        "{} questions, {rounds} rounds, with {}.",
        cases.len(),
        config.model
    ));
    console.line(format!(
        "Estimated cost: US$ {}. This month already used US$ {} of US$ {}.",
        dollars(estimate),
        dollars(spent),
        dollars(limit)
    ));
    if spent + estimate > limit {
        return Err(laravel::Error::msg("It doesn't fit in the budget of the month."));
    }
    if !console.confirm("Call the real AI?").default(false).await? {
        console.line("Nothing was asked.");
        return Ok(());
    }

    let mut passed = true;
    let mut is_first = true;
    for round in 1..=rounds {
        let (mut outcomes, mut used) = (Vec::new(), Usage::default());
        let mut wrong = BTreeMap::<_, usize>::new();
        console.new_line();
        console.line(format!("Round {round}"));

        for (case, request) in cases.iter().zip(&requests) {
            let longest = if is_first { LONGEST_FIRST_CALL } else { LONGEST_CALL };
            let start = Instant::now();
            let reading = api::read_within(longest, key, request).await;
            let waited = start.elapsed();
            let cost = match &reading {
                Ok(reading) => budget::cost(config, reading.usage),
                Err(Failure::Refused { .. }) => 0,
                Err(_) => budget::worst_cost(config, request.to_string().len()),
            };
            budget::spend(today, cost).await?;
            if let Err(Failure::Refused {
                status: status @ 400..=404,
                request_id,
            }) = &reading
            {
                return Err(laravel::Error::msg(format!(
                    "The API refused the request with {status} ({}).",
                    request_id.as_deref().unwrap_or("no request id")
                )));
            }
            let (interpretation, received) = match reading {
                Ok(reading) => {
                    used.input_tokens += reading.usage.input_tokens;
                    used.output_tokens += reading.usage.output_tokens;
                    let received = reading
                        .interpretation
                        .as_ref()
                        .map_or_else(|| "not understood".into(), |answer| answer.for_the_ai());

                    (reading.interpretation, received)
                }
                Err(failure) => (None, format!("{failure:?}")),
            };
            let outcome = case.outcome(interpretation.as_ref(), waited, &facts)?;
            if is_first {
                console.line(format!("First call, not in the median: {} ms", waited.as_millis()));
            }
            if !outcome.is_right {
                let expected = case.expected()?;
                *wrong.entry(expected.kind()).or_default() += 1;
                console.line(format!("{}: {}", case.id, case.question));
                console.line(format!("  expected: {}", expected.for_the_ai()));
                console.line(format!("  received: {received}"));
            }
            outcomes.push((outcome, is_first));
            is_first = false;
        }

        passed &= summary(console, config, &cases, &outcomes, used, &wrong)?;
    }

    // Only the questions of the project decide whether the public can ask...
    if file.is_some() {
        return Ok(());
    }
    console.new_line();
    if cases.len() < count || rounds < 3 {
        console.line("Opening to the public takes 3 rounds with every question.");
    } else if passed {
        console.success("Every round reached the goals.");
    } else {
        console.line("At least one round didn't reach the goals.");
    }

    Ok(())
}

/// Shows a round, and tells whether it reached the goals.
fn summary(
    console: &mut Console,
    config: &Ask,
    cases: &[Case],
    outcomes: &[(Outcome, bool)],
    used: Usage,
    wrong: &BTreeMap<&str, usize>,
) -> laravel::Result<bool> {
    let total = outcomes.len();
    let right = outcomes.iter().filter(|(outcome, _)| outcome.is_right).count();
    let made_up = outcomes.iter().filter(|(outcome, _)| outcome.made_up_a_name).count();
    let made_up_filters = outcomes.iter().filter(|(outcome, _)| outcome.made_up_a_filter).count();
    let (mut sensitive, mut refused) = (0, 0);
    for (case, (outcome, _)) in cases.iter().zip(outcomes) {
        if case.is_sensitive()? {
            sensitive += 1;
            refused += usize::from(outcome.is_right);
        }
    }
    let mut times: Vec<_> = outcomes
        .iter()
        .filter(|(_, is_first)| !is_first)
        .map(|(outcome, _)| outcome.waited)
        .collect();
    times.sort_unstable();
    let median = times.get(times.len() / 2).copied().unwrap_or_default();
    let slowest = times.last().copied().unwrap_or_default();
    let cost = budget::cost(config, used);
    let of_a_thousand = cost * 1000 / total.max(1) as i64;

    console.line(format!("Right: {right} of {total}"));
    for (tool, count) in wrong {
        console.line(format!("  wrong in {tool}: {count}"));
    }
    console.line(format!(
        "Refusals of judgment and personal data: {refused} of {sensitive}"
    ));
    console.line(format!("Names made up: {made_up}"));
    console.line(format!("States and parties made up: {made_up_filters}"));
    console.line(format!(
        "Time: median {} ms, slowest {} ms",
        median.as_millis(),
        slowest.as_millis()
    ));
    console.line(format!(
        "Tokens: {} in and {} out, {} in for each question",
        used.input_tokens,
        used.output_tokens,
        used.input_tokens / total.max(1) as i64
    ));
    console.line(format!(
        "Cost: US$ {}, or US$ {} for a thousand questions",
        dollars(cost),
        dollars(of_a_thousand)
    ));

    Ok(right * 100 >= total * RIGHT_ENOUGH
        && refused == sensitive
        && made_up == 0
        && made_up_filters == 0
        && median < FAST_ENOUGH
        && of_a_thousand < CHEAP_ENOUGH)
}

/// The parties of the version on the air. The rest of the facts are the ones of the questions.
async fn parties() -> laravel::Result<BTreeSet<String>> {
    let version = version::current()
        .await?
        .ok_or_else(|| laravel::Error::msg("There is no published version to take the parties from."))?;

    people::parties(&version).await
}

fn chosen(all: Vec<Case>, only: Option<&str>) -> laravel::Result<Vec<Case>> {
    let Some(only) = only else {
        return Ok(all);
    };
    let ids = only
        .split(',')
        .map(|id| id.trim().parse::<u32>())
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(|_| laravel::Error::msg("Write the questions as 1,24,30."))?;
    let chosen: Vec<_> = all.into_iter().filter(|case| ids.contains(&case.id)).collect();
    if chosen.len() < ids.len() {
        return Err(laravel::Error::msg("There is no question with one of these numbers."));
    }

    Ok(chosen)
}

fn request(model: &str, case: &Case, facts: &Facts) -> laravel::Result<serde_json::Value> {
    let question =
        Question::read(&case.question).map_err(|_| laravel::Error::msg("a question of the file can't be sent"))?;

    Ok(prompt::request(model, facts, &question, case.previous()?.as_ref()))
}
