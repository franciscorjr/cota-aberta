use laravel::console::{Console, command};
use laravel::time::civil::Date;

use crate::config::ask::Ask;
use crate::services::ask::budget::{self, CENT, month_of};
use crate::services::ask::reply::Kind;
use crate::services::ask::usage;
use crate::services::site::version;

/// Show how many questions were asked in a month, how they ended and what the AI cost.
#[command("questions:usage")]
pub async fn questions_usage(
    /// The month, such as 2026-12. The current one if missing.
    #[arg(long)]
    month: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let first: Date = match month {
        Some(month) => format!("{month}-01")
            .parse()
            .map_err(|_| laravel::Error::msg("Write the month as 2026-12."))?,
        None => version::today().first_of_month(),
    };
    let lines = usage::of_month(first).await?;
    let spent = budget::spent(&month_of(first)).await?;
    let limit = laravel::config().section::<Ask>().monthly_budget_cents;
    let count = |outcome: Kind| -> i64 {
        lines
            .iter()
            .filter(|line| line.outcome == outcome.code())
            .map(|line| line.questions)
            .sum()
    };
    let questions: i64 = lines.iter().map(|line| line.questions).sum();
    let waited: i64 = lines.iter().map(|line| line.waited).sum();

    console.line(format!("Questions in {}: {questions}.", month_of(first)));
    console.line(format!("Read by the AI: {}.", spent.questions));
    console.line(format!("Not understood: {}.", count(Kind::NotUnderstood)));
    console.line(format!("Errors: {}.", count(Kind::Unavailable)));
    if spent.questions > 0 {
        console.line(format!("Average time of the AI: {} ms.", waited / spent.questions));
    }
    // The evaluations are in the cost too...
    console.line(format!(
        "Estimated cost: US$ {} of US$ {}.{:02}.",
        dollars(spent.cost),
        limit / 100,
        limit % 100
    ));
    if !lines.is_empty() {
        console.new_line();
        console.table(
            ["Tool", "Outcome", "Questions", "Input tokens", "Output tokens"],
            lines.iter().map(|line| {
                [
                    line.tool.clone(),
                    line.outcome.clone(),
                    line.questions.to_string(),
                    line.input_tokens.to_string(),
                    line.output_tokens.to_string(),
                ]
            }),
        );
    }

    Ok(())
}

/// With four decimal places, because a question costs less than a cent. Rounded up.
pub fn dollars(billionths: i64) -> String {
    const PLACE: i64 = CENT / 100;
    let units = (billionths + PLACE - 1) / PLACE;

    format!("{}.{:04}", units / 10_000, units % 10_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cost_is_never_shown_as_less_than_it_is() {
        for (cost, text) in [
            (0, "0.0000"),
            (1, "0.0001"),
            (430_000, "0.0005"),
            (5_000_000_000, "5.0000"),
        ] {
            assert_eq!(dollars(cost), text);
        }
    }
}
