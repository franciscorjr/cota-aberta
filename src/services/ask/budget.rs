//! What the AI may cost. Each question reserves its place and the most it can cost before the call, so
//! that simultaneous ones can't go over the limits together.

use laravel::db;
use laravel::time::civil::Date;

use super::api::{ATTEMPTS, Usage};
use super::prompt::MAX_OUTPUT_TOKENS;
use crate::config::ask::Ask;

/// Billionths of a dollar in a cent.
pub const CENT: i64 = 10_000_000;

#[derive(Debug, Default, PartialEq, Eq, db::FromRow)]
pub struct Spent {
    pub questions: i64,
    /// In billionths of a dollar.
    pub cost: i64,
}

/// A place among the questions of the day, with the money that its call may use.
#[must_use = "the money stays reserved until it is settled"]
#[derive(Debug)]
pub struct Reservation {
    day: String,
    month: String,
    cost: i64,
}

pub fn cost(config: &Ask, usage: Usage) -> i64 {
    usage.input_tokens * config.input_price.0 + usage.output_tokens * config.output_price.0
}

/// The most a request can cost with every attempt. A token has at least one byte.
pub fn worst_cost(config: &Ask, request_bytes: usize) -> i64 {
    let usage = Usage {
        input_tokens: request_bytes as i64,
        output_tokens: MAX_OUTPUT_TOKENS,
    };

    cost(config, usage) * i64::from(ATTEMPTS)
}

/// A place for one question, or `None` when the day or the month has no more.
pub async fn reserve(config: &Ask, today: Date, cost: i64) -> laravel::Result<Option<Reservation>> {
    let (day, month) = (today.to_string(), month_of(today));

    db::transaction(async |_| {
        // Always in this order, so that two questions never wait for each other...
        let of_month = lock(&month).await?;
        let of_day = lock(&day).await?;
        if of_day.questions >= config.daily_limit || of_month.cost + cost > config.monthly_budget_cents * CENT {
            return Ok(None);
        }
        add(&day, &month, 1, cost).await?;

        Ok(Some(Reservation {
            day: day.clone(),
            month: month.clone(),
            cost,
        }))
    })
    .await
}

impl Reservation {
    /// Replaces the most it could cost by what it did.
    pub async fn settle(self, cost: i64) -> laravel::Result<()> {
        add(&self.day, &self.month, 0, cost - self.cost).await
    }
}

/// Adds a cost that no visitor caused. It counts for the month, but not as a question.
pub async fn spend(today: Date, cost: i64) -> laravel::Result<()> {
    let month = month_of(today);
    db::transaction(async |_| {
        lock(&month).await?;
        db::query!("UPDATE question_budgets SET cost = cost + {cost} WHERE period = {month}")
            .update()
            .await?;

        Ok(())
    })
    .await
}

/// What a month already used, such as `2026-12`.
pub async fn spent(month: &str) -> laravel::Result<Spent> {
    let spent = db::query!("SELECT questions, cost FROM question_budgets WHERE period = {month}")
        .select_one_as()
        .await?;

    Ok(spent.unwrap_or_default())
}

pub fn month_of(day: Date) -> String {
    day.strftime("%Y-%m").to_string()
}

/// The row of a period, created if needed, which nobody else changes until the transaction ends.
async fn lock(period: &str) -> laravel::Result<Spent> {
    db::query!("INSERT INTO question_budgets (period) VALUES ({period}) ON CONFLICT DO NOTHING")
        .insert()
        .await?;
    let spent = db::query!("SELECT questions, cost FROM question_budgets WHERE period = {period} FOR UPDATE")
        .select_one_as()
        .await?;

    Ok(spent.unwrap_or_default())
}

async fn add(day: &str, month: &str, questions: i64, cost: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE question_budgets SET questions = questions + {questions}, cost = cost + {cost}
         WHERE period IN ({day}, {month})"
    )
    .update()
    .await?;

    Ok(())
}
