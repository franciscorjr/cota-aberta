//! The options of the pages, each with the URL it opens, so that no URL is built in the browser.

use cota_core::timeline::{Month, Period, Timeline};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub label: String,
    pub url: String,
    pub selected: bool,
}

impl Choice {
    pub fn new(label: impl Into<String>, url: String, selected: bool) -> Self {
        Self {
            label: label.into(),
            url,
            selected,
        }
    }
}

/// The options of a filter after the one that removes it.
pub fn with_all(label: &str, url: String, selected: bool, choices: impl IntoIterator<Item = Choice>) -> Vec<Choice> {
    std::iter::once(Choice::new(label, url, selected))
        .chain(choices)
        .collect()
}

/// The periods of a page. The legislatures are only listed when there is more than one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodChoices {
    pub legislatures: Vec<Choice>,
    pub periods: Vec<Choice>,
    /// Such as `2025`, or `2023 a 2026` for a legislature.
    pub label: String,
    pub is_year: bool,
    /// Whether every month of the period is settled.
    pub is_closed: bool,
    pub settled_until: Option<Month>,
}

impl PeriodChoices {
    pub fn new(timeline: &Timeline, legislatures: &[i32], current: Period, url: impl Fn(Period) -> String) -> Self {
        let legislature = current.legislature();
        let choice = |label: String, period: Period, selected| Choice::new(label, url(period), selected);
        let whole = Period::Legislature(legislature);
        let mut periods = vec![choice("Mandato".into(), whole, current == whole)];
        periods.extend(
            timeline
                .years(legislature)
                .into_iter()
                .map(|year| choice(year.to_string(), year, current == year)),
        );
        let legislatures = if legislatures.len() > 1 {
            legislatures
                .iter()
                .map(|number| {
                    let period = Period::Legislature(*number);
                    let ((first, _), (last, _)) = period.months();

                    choice(format!("{first} a {last}"), period, *number == legislature)
                })
                .collect()
        } else {
            Vec::new()
        };

        Self {
            legislatures,
            periods,
            label: label(timeline, current),
            is_year: current.is_year(),
            is_closed: timeline.is_closed(current),
            settled_until: timeline.settled(current).map(|(_, last)| last),
        }
    }
}

/// A legislature is named by its years that have started.
fn label(timeline: &Timeline, period: Period) -> String {
    match (period, timeline.years(period.legislature()).as_slice()) {
        (Period::Legislature(_), [first, .., last]) => format!("{first} a {last}"),
        (Period::Legislature(_), [only]) => only.to_string(),
        _ => period.to_string(),
    }
}
