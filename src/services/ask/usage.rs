//! How many questions were asked and how they ended, day by day. No text, name, address or code of who
//! asked.

use laravel::db;
use laravel::time::civil::Date;

use super::api::Usage;
use super::reply::Kind;

/// How a question ended.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    /// The tool that was chosen, if any.
    pub tool: Option<&'static str>,
    pub outcome: Kind,
    pub usage: Usage,
    /// The time the AI took, in milliseconds.
    pub waited: i64,
}

const NO_TOOL: &str = "none";

#[derive(Debug, PartialEq, Eq, db::FromRow)]
pub struct Line {
    pub tool: String,
    pub outcome: String,
    pub questions: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub waited: i64,
}

pub async fn record(day: Date, event: Event) -> laravel::Result<()> {
    let (tool, outcome) = (event.tool.unwrap_or(NO_TOOL), event.outcome.code());
    let Usage {
        input_tokens,
        output_tokens,
    } = event.usage;
    let waited = event.waited;

    db::query!(
        "INSERT INTO question_usage (day, tool, outcome, questions, input_tokens, output_tokens, waited)
         VALUES ({day}, {tool}, {outcome}, 1, {input_tokens}, {output_tokens}, {waited})
         ON CONFLICT (day, tool, outcome) DO UPDATE SET
             questions = question_usage.questions + 1,
             input_tokens = question_usage.input_tokens + excluded.input_tokens,
             output_tokens = question_usage.output_tokens + excluded.output_tokens,
             waited = question_usage.waited + excluded.waited"
    )
    .insert()
    .await?;

    Ok(())
}

/// The questions of a month, by tool and by how they ended.
pub async fn of_month(first: Date) -> laravel::Result<Vec<Line>> {
    db::query!(
        "SELECT tool, outcome, sum(questions)::bigint AS questions, sum(input_tokens)::bigint AS input_tokens,
                sum(output_tokens)::bigint AS output_tokens, sum(waited)::bigint AS waited
         FROM question_usage
         WHERE day >= {first} AND day < {first}::date + interval '1 month'
         GROUP BY tool, outcome
         ORDER BY tool, outcome"
    )
    .select_as()
    .await
}
