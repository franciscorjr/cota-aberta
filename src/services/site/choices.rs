//! The options of the pages, each with the URL it opens, so that no URL is built in the browser.

use cota_core::timeline::{Month, Period, Span, Timeline};
use serde::Serialize;

use super::filters::month_code;
use super::notes;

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
    /// Such as `2025`, `2023 a 2026` for a legislature, or `março a julho de 2025` for a range.
    pub label: String,
    pub is_year: bool,
    /// Whether every month of the period is settled.
    pub is_closed: bool,
    pub settled_until: Option<Month>,
    pub is_range: bool,
    /// Why a range has fewer months than it was asked for.
    pub cut: Option<String>,
}

impl PeriodChoices {
    pub fn new(
        timeline: &Timeline,
        legislatures: &[i32],
        current: impl Into<Span>,
        url: impl Fn(Period) -> String,
    ) -> Self {
        let current = current.into();
        let legislature = current.legislature();
        let choice = |label: String, period: Period, selected| Choice::new(label, url(period), selected);
        let whole = Period::Legislature(legislature);
        let mut periods = vec![choice("Mandato".into(), whole, current == whole.into())];
        periods.extend(
            timeline
                .years(legislature)
                .into_iter()
                .map(|year| choice(year.to_string(), year, current == year.into())),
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
            label: match current {
                Span::Period(period) => label(timeline, period),
                Span::Months(..) => notes::range_label(timeline, current),
            },
            is_year: matches!(current, Span::Period(Period::Year(_))),
            is_closed: timeline.is_closed(current),
            settled_until: timeline.settled(current).map(|(_, last)| last),
            is_range: current.is_range(),
            cut: notes::cut_range(timeline, current),
        }
    }
}

/// The form that chooses the months of a range.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthChoices {
    /// The settled months of the legislature, such as `2025-03`. Without one, there is nothing to choose.
    pub options: Vec<String>,
    pub first: String,
    pub last: String,
    pub other_fields: Vec<(&'static str, String)>,
}

impl MonthChoices {
    /// Starts with the months of the page.
    pub fn new(timeline: &Timeline, current: Span, other_fields: Vec<(&'static str, String)>) -> Option<Self> {
        let whole = timeline.settled(Period::Legislature(current.legislature()))?;
        let (first, last) = timeline.settled(current).unwrap_or((whole.1, whole.1));

        Some(Self {
            options: cota_core::period::months(whole.0, whole.1).map(month_code).collect(),
            first: month_code(first),
            last: month_code(last),
            other_fields,
        })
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
