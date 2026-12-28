//! The periods a visitor can choose, and which of their months count.

use std::fmt;

use crate::period::{self, Date, legislature, legislature_days};
use crate::ranking::MIN_EXERCISE_DAYS;

/// A year and a month.
pub type Month = (i32, u8);

/// A legislature or a year. The first year of a legislature starts in February, and its January
/// belongs only to the legislature that ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Period {
    Legislature(i32),
    Year(i32),
}

impl Period {
    /// Reads the value of a URL, such as `57` or `2025`, without checking if the site has it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text.starts_with(['0', '+', '-']) {
            return None;
        }

        match (text.len(), text.parse().ok()?) {
            (2, number) => Some(Self::Legislature(number)),
            (4, year) => Some(Self::Year(year)),
            _ => None,
        }
    }

    /// The legislature the period belongs to.
    #[must_use]
    pub fn legislature(self) -> i32 {
        match self {
            Self::Legislature(number) => number,
            Self::Year(year) => legislature(year, 12),
        }
    }

    /// The first and the last month, whether or not they have started.
    #[must_use]
    pub fn months(self) -> (Month, Month) {
        match self {
            Self::Legislature(number) => {
                let (first, last) = legislature_days(number);

                ((first.year, first.month), (last.year, last.month))
            }
            Self::Year(year) => {
                let start = legislature_days(self.legislature()).0;
                let first = if start.year == year { start.month } else { 1 };

                ((year, first), (year, 12))
            }
        }
    }

    #[must_use]
    pub fn contains(self, month: Month) -> bool {
        let (first, last) = self.months();

        (first..=last).contains(&month)
    }

    #[must_use]
    pub fn is_year(self) -> bool {
        matches!(self, Self::Year(_))
    }
}

impl fmt::Display for Period {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Legislature(number) | Self::Year(number) => number.fmt(formatter),
        }
    }
}

/// The months a page adds up: a period, or a range from one month to another, both included. Only
/// [`Timeline::range`] makes a range, which then is always inside of a legislature of the site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Period(Period),
    Months(Month, Month),
}

impl From<Period> for Span {
    fn from(period: Period) -> Self {
        Self::Period(period)
    }
}

impl Span {
    /// The first and the last month, whether or not they are settled.
    #[must_use]
    pub fn months(self) -> (Month, Month) {
        match self {
            Self::Period(period) => period.months(),
            Self::Months(first, last) => (first, last),
        }
    }

    #[must_use]
    pub fn legislature(self) -> i32 {
        let ((year, month), _) = self.months();

        legislature(year, month)
    }

    /// The smallest period that has all of the months, for the pages that don't have ranges.
    #[must_use]
    pub fn period(self) -> Period {
        match self {
            Self::Period(period) => period,
            Self::Months(first, last) => Some(Period::Year(first.0))
                .filter(|year| year.contains(first) && year.contains(last))
                .unwrap_or(Period::Legislature(self.legislature())),
        }
    }

    #[must_use]
    pub fn is_range(self) -> bool {
        matches!(self, Self::Months(..))
    }
}

/// Why two months aren't a range of the site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRange {
    /// The last month comes before the first.
    Inverted,
    /// A month from before the first legislature of the site, or that hasn't started.
    Outside,
    /// A month whose base quota isn't known yet.
    Withheld,
    TwoLegislatures,
}

/// The months of a version of the data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeline {
    pub first: Month,
    /// The last month of the version: the one it was made in, which is still open, unless some are withheld.
    pub current: Month,
    /// The last settled month, once there is one.
    pub settled_until: Option<Month>,
    /// The first month that started but has no base quota yet. It stays out, as the next ones do.
    pub withheld_from: Option<Month>,
}

impl Timeline {
    #[must_use]
    pub fn new(first_legislature: i32, today: Date, settled_until: Option<Month>) -> Self {
        let first = legislature_days(first_legislature).0;

        Self {
            first: (first.year, first.month),
            current: (today.year, today.month),
            settled_until,
            withheld_from: None,
        }
    }

    /// Ends in a month, when the base quota of the next ones isn't known.
    #[must_use]
    pub fn covered_until(self, last: Option<Month>) -> Self {
        let Some(last) = last.filter(|last| *last < self.current) else {
            return self;
        };

        Self {
            current: last,
            settled_until: self.settled_until.map(|settled| settled.min(last)),
            withheld_from: Some(next_month(last)),
            ..self
        }
    }

    /// Whether a month is after the last base quota, even if it hasn't started.
    #[must_use]
    pub fn withholds(&self, month: Month) -> bool {
        self.withheld_from.is_some_and(|first| first <= month)
    }

    #[must_use]
    pub fn legislatures(&self) -> Vec<i32> {
        (legislature(self.first.0, self.first.1)..=legislature(self.current.0, self.current.1)).collect()
    }

    /// The years of a legislature that have started, in order.
    #[must_use]
    pub fn years(&self, legislature: i32) -> Vec<Period> {
        (self.first.0..=self.current.0)
            .map(Period::Year)
            .filter(|period| period.legislature() == legislature && self.has(*period))
            .collect()
    }

    /// Whether at least a month of the period has started.
    #[must_use]
    pub fn has(&self, period: Period) -> bool {
        let (first, _) = period.months();

        first >= self.first && first <= self.current
    }

    /// The range from one month to another. When it is the same as a period with every month
    /// settled, it is that period: any other one would go on changing with the months it still has to
    /// settle.
    pub fn range(&self, first: Month, last: Month) -> Result<Span, NoRange> {
        if first > last {
            return Err(NoRange::Inverted);
        }
        if first >= self.first && self.withholds(last) {
            return Err(NoRange::Withheld);
        }
        if first < self.first || last > self.current {
            return Err(NoRange::Outside);
        }
        let number = legislature(first.0, first.1);
        if number != legislature(last.0, last.1) {
            return Err(NoRange::TwoLegislatures);
        }

        Ok([Period::Year(first.0), Period::Legislature(number)]
            .into_iter()
            .find(|period| period.months() == (first, last) && self.is_closed(*period))
            .map_or(Span::Months(first, last), Span::Period))
    }

    /// The range without the months that aren't settled, which always adds up to the same. A period,
    /// or a range without a settled month, stays as it is.
    #[must_use]
    pub fn only_settled(&self, span: Span) -> Span {
        match (span, self.settled(span)) {
            (Span::Months(..), Some((first, last))) => self.range(first, last).unwrap_or(span),
            _ => span,
        }
    }

    /// The fewest days in office someone needs to be compared: every day, in a range with fewer than
    /// the common minimum.
    #[must_use]
    pub fn min_exercise_days(&self, span: impl Into<Span>) -> i64 {
        let span = span.into();
        match self.settled(span) {
            Some((first, last)) if span.is_range() => period::days_between(first, last).min(MIN_EXERCISE_DAYS),
            _ => MIN_EXERCISE_DAYS,
        }
    }

    /// How many days the settled months of a period have.
    #[must_use]
    pub fn settled_days(&self, span: impl Into<Span>) -> Option<i64> {
        self.settled(span)
            .map(|(first, last)| period::days_between(first, last))
    }

    /// The months of a period that have started, some of which may still be partial.
    #[must_use]
    pub fn started(&self, span: impl Into<Span>) -> (Month, Month) {
        let (first, last) = span.into().months();

        (first, last.min(self.current))
    }

    /// The settled months of a period, if it has any.
    #[must_use]
    pub fn settled(&self, span: impl Into<Span>) -> Option<(Month, Month)> {
        let (first, last) = span.into().months();
        let last = last.min(self.settled_until?);

        (first <= last).then_some((first, last))
    }

    #[must_use]
    pub fn is_settled(&self, month: Month) -> bool {
        self.settled_until.is_some_and(|last| month <= last)
    }

    /// Whether every month of the period is settled.
    #[must_use]
    pub fn is_closed(&self, span: impl Into<Span>) -> bool {
        self.is_settled(span.into().months().1)
    }

    /// The newest legislature with enough settled days to have a ranking. Before there is one, the newest
    /// with a settled month.
    #[must_use]
    pub fn newest_compared_legislature(&self) -> Option<Period> {
        let settled: Vec<_> = self
            .legislatures()
            .into_iter()
            .rev()
            .map(Period::Legislature)
            .filter_map(|period| Some((period, self.settled_days(period)?)))
            .collect();

        settled
            .iter()
            .find(|(_, days)| *days >= MIN_EXERCISE_DAYS)
            .or(settled.first())
            .map(|(period, _)| *period)
    }

    /// The period the ranking opens in: the last closed year. Before there is one, the last year.
    #[must_use]
    pub fn default_period(&self) -> Period {
        self.default_among(|_| true)
            .unwrap_or(Period::Legislature(legislature(self.current.0, self.current.1)))
    }

    /// The period a deputy's page opens in: the last closed year with days in office, or else the
    /// last year with them. Someone in office only in the January that ends a legislature has no
    /// year, so the legislature is used.
    #[must_use]
    pub fn default_period_of(&self, months_in_office: &[Month]) -> Option<Period> {
        let last = *months_in_office.iter().max()?;

        self.default_among(|year| months_in_office.iter().any(|month| year.contains(*month)))
            .or(Some(Period::Legislature(legislature(last.0, last.1))))
    }

    fn default_among(&self, accepts: impl Fn(Period) -> bool) -> Option<Period> {
        let years: Vec<_> = (self.first.0..=self.current.0)
            .rev()
            .map(Period::Year)
            .filter(|year| self.has(*year) && accepts(*year))
            .collect();

        years
            .iter()
            .find(|year| self.is_closed(**year))
            .or(years.first())
            .copied()
    }
}

fn next_month((year, month): Month) -> Month {
    if month == 12 { (year + 1, 1) } else { (year, month + 1) }
}

#[cfg(test)]
mod tests {
    use super::{Month, NoRange, Period, Span, Timeline};
    use crate::period::{Date, last_settled_month};

    fn on(year: i32, month: u8, day: u8) -> Timeline {
        let today = Date::new(year, month, day);

        Timeline::new(57, today, Some(last_settled_month(today)))
    }

    fn codes(periods: &[Period]) -> Vec<String> {
        periods.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn values_are_read_strictly() {
        assert_eq!(Period::parse("57"), Some(Period::Legislature(57)));
        assert_eq!(Period::parse("2025"), Some(Period::Year(2025)));
        for text in ["", "5", "057", "+57", "-57", "20255", "2025 ", "abcd"] {
            assert_eq!(Period::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_first_year_of_a_legislature_starts_in_february() {
        for (text, months) in [
            ("57", ((2023, 2), (2027, 1))),
            ("2023", ((2023, 2), (2023, 12))),
            ("2024", ((2024, 1), (2024, 12))),
            ("2026", ((2026, 1), (2026, 12))),
            ("58", ((2027, 2), (2031, 1))),
            ("2027", ((2027, 2), (2027, 12))),
            ("2028", ((2028, 1), (2028, 12))),
        ] {
            assert_eq!(Period::parse(text).unwrap().months(), months, "{text}");
        }
        assert_eq!(Period::Year(2026).legislature(), 57);
        assert_eq!(Period::Year(2027).legislature(), 58);
    }

    #[test]
    fn today_opens_in_2025() {
        let timeline = on(2026, 12, 24);

        assert_eq!(timeline.legislatures(), [57]);
        assert_eq!(codes(&timeline.years(57)), ["2023", "2024", "2025", "2026"]);
        assert_eq!(timeline.default_period(), Period::Year(2025));
        assert_eq!(timeline.settled(Period::Year(2026)), Some(((2026, 1), (2026, 8))));
        assert_eq!(timeline.started(Period::Year(2026)), ((2026, 1), (2026, 12)));
        assert_eq!(timeline.settled(Period::Legislature(57)), Some(((2023, 2), (2026, 8))));
        assert!(timeline.is_closed(Period::Year(2025)) && !timeline.is_closed(Period::Year(2026)));
        assert!(!timeline.has(Period::Year(2027)) && !timeline.has(Period::Year(2022)));
        assert!(!timeline.has(Period::Legislature(56)) && !timeline.has(Period::Legislature(58)));
    }

    #[test]
    fn january_of_2027_belongs_only_to_the_57th() {
        let timeline = on(2027, 1, 20);

        assert_eq!(timeline.legislatures(), [57]);
        assert_eq!(codes(&timeline.years(57)), ["2023", "2024", "2025", "2026"]);
        assert!(!timeline.has(Period::Year(2027)));
        assert_eq!(timeline.started(Period::Legislature(57)).1, (2027, 1));
        assert!(Period::Legislature(57).contains((2027, 1)) && !Period::Year(2027).contains((2027, 1)));
    }

    #[test]
    fn the_58th_has_its_own_years() {
        let timeline = on(2028, 3, 30);

        assert_eq!(timeline.legislatures(), [57, 58]);
        assert_eq!(codes(&timeline.years(57)), ["2023", "2024", "2025", "2026"]);
        assert_eq!(codes(&timeline.years(58)), ["2027", "2028"]);
        assert_eq!(timeline.default_period(), Period::Year(2027));
        // Nothing of the 58th is settled when it starts.
        let start = on(2027, 2, 1);
        assert_eq!(start.legislatures(), [57, 58]);
        assert_eq!(start.settled(Period::Year(2027)), None);
        assert_eq!(start.settled(Period::Legislature(58)), None);
        assert_eq!(start.default_period(), Period::Year(2025));
    }

    #[test]
    fn a_new_legislature_waits_for_its_ranking() {
        for (today, expected) in [
            ((2023, 7, 1), Some(57)),  // the first one of the site doesn't wait for anything
            ((2027, 5, 29), Some(57)), // 28 days, only February
            ((2027, 8, 28), Some(57)), // 89 days, until April
            ((2027, 8, 29), Some(58)),
        ] {
            let (year, month, day) = today;
            assert_eq!(
                on(year, month, day).newest_compared_legislature(),
                expected.map(Period::Legislature),
                "{today:?}"
            );
        }
        let start = Timeline::new(57, Date::new(2023, 3, 1), None);
        assert_eq!(start.newest_compared_legislature(), None);
    }

    #[test]
    fn months_without_a_base_quota_stay_out() {
        // Until the last month of the tables, nothing changes.
        assert_eq!(on(2027, 1, 31).covered_until(Some((2027, 1))), on(2027, 1, 31));
        assert_eq!(on(2027, 2, 1).covered_until(None), on(2027, 2, 1));

        let timeline = on(2027, 5, 29).covered_until(Some((2027, 1)));
        assert_eq!(timeline.legislatures(), [57]);
        assert!(!timeline.has(Period::Year(2027)) && !timeline.has(Period::Legislature(58)));
        assert_eq!(timeline.settled_until, Some((2027, 1)));
        assert!(timeline.is_closed(Period::Legislature(57)));
        assert_eq!(timeline.default_period(), Period::Year(2026));
        assert_eq!(timeline.withheld_from, Some((2027, 2)));
        assert!(timeline.withholds((2027, 2)) && !timeline.withholds((2027, 1)));
        assert_eq!(timeline.range((2027, 2), (2027, 3)), Err(NoRange::Withheld));
        assert_eq!(timeline.range((2026, 12), (2027, 2)), Err(NoRange::Withheld));
        assert_eq!(timeline.range((2022, 2), (2027, 2)), Err(NoRange::Outside));
        // The tables may also end with a year.
        let timeline = on(2028, 2, 1).covered_until(Some((2027, 12)));
        assert_eq!(timeline.withheld_from, Some((2028, 1)));
    }

    #[test]
    fn a_version_without_a_closed_year_opens_in_the_last_one() {
        assert_eq!(on(2023, 7, 1).default_period(), Period::Year(2023));
        let timeline = Timeline::new(57, Date::new(2023, 3, 1), None);
        assert_eq!(timeline.settled(Period::Year(2023)), None);
        assert_eq!(timeline.default_period(), Period::Year(2023));
    }

    #[test]
    fn a_deputy_opens_in_the_last_closed_year_in_office() {
        let timeline = on(2026, 12, 24);
        let period = |months: &[Month]| timeline.default_period_of(months).map(|period| period.to_string());

        for (months, expected) in [
            (&[(2023, 5), (2025, 12), (2026, 1)][..], "2025"),
            (&[(2023, 5)], "2023"),
            (&[(2024, 1)], "2024"),
            (&[(2024, 3), (2026, 3)], "2024"),
            (&[(2026, 3)], "2026"),
            (&[(2026, 11)], "2026"), // only months that aren't settled
        ] {
            assert_eq!(period(months).as_deref(), Some(expected), "{months:?}");
        }
        assert_eq!(period(&[]), None);
        assert_eq!(
            on(2027, 1, 20).default_period_of(&[(2027, 1)]),
            Some(Period::Legislature(57))
        );
    }

    #[test]
    fn a_range_stays_inside_of_a_legislature_of_the_site() {
        let timeline = on(2028, 3, 30);
        let range = |first, last| timeline.range(first, last);

        assert_eq!(range((2024, 11), (2025, 2)), Ok(Span::Months((2024, 11), (2025, 2))));
        assert_eq!(range((2025, 4), (2025, 4)), Ok(Span::Months((2025, 4), (2025, 4))));
        for (first, last, reason) in [
            ((2025, 7), (2025, 3), NoRange::Inverted),
            ((2023, 1), (2023, 3), NoRange::Outside),
            ((2028, 1), (2028, 4), NoRange::Outside),
            ((2026, 12), (2027, 2), NoRange::TwoLegislatures),
            ((2027, 1), (2027, 2), NoRange::TwoLegislatures),
        ] {
            assert_eq!(range(first, last), Err(reason), "{first:?} {last:?}");
        }
        // The January that ends a legislature belongs to it.
        assert_eq!(range((2026, 12), (2027, 1)), Ok(Span::Months((2026, 12), (2027, 1))));
    }

    #[test]
    fn only_a_closed_period_takes_the_place_of_a_range() {
        let timeline = on(2026, 12, 24);
        let months = |first, last| Ok(Span::Months(first, last));

        assert_eq!(timeline.range((2025, 1), (2025, 12)), Ok(Period::Year(2025).into()));
        assert_eq!(timeline.range((2023, 2), (2023, 12)), Ok(Period::Year(2023).into()));
        // The settled months of an open year would become other ones with time.
        assert_eq!(timeline.range((2026, 1), (2026, 8)), months((2026, 1), (2026, 8)));
        assert_eq!(timeline.range((2026, 1), (2026, 12)), months((2026, 1), (2026, 12)));
        assert_eq!(timeline.range((2023, 2), (2026, 8)), months((2023, 2), (2026, 8)));
        let after = on(2028, 3, 30);
        assert_eq!(after.range((2023, 2), (2027, 1)), Ok(Period::Legislature(57).into()));
    }

    #[test]
    fn a_range_ends_in_the_last_settled_month() {
        let timeline = on(2026, 12, 24);
        let long = Span::Months((2026, 6), (2026, 10));
        let recent = Span::Months((2026, 9), (2026, 10));

        assert_eq!(timeline.settled(long), Some(((2026, 6), (2026, 8))));
        assert_eq!(timeline.only_settled(long), Span::Months((2026, 6), (2026, 8)));
        assert!(!timeline.is_closed(long));
        assert_eq!(timeline.settled(recent), None);
        assert_eq!(timeline.only_settled(recent), recent);
        assert_eq!(
            timeline.only_settled(Period::Year(2026).into()),
            Period::Year(2026).into()
        );
    }

    #[test]
    fn a_short_range_needs_every_day() {
        let timeline = on(2026, 12, 24);
        for (first, last, days) in [
            ((2025, 2), (2025, 2), 28),
            ((2024, 2), (2024, 2), 29),
            ((2025, 4), (2025, 4), 30),
            ((2025, 2), (2025, 4), 89),
            ((2024, 2), (2024, 4), 90),
            ((2025, 3), (2025, 7), 90),  // of 153
            ((2026, 8), (2026, 12), 31), // only August is settled
            ((2026, 9), (2026, 9), 90),
        ] {
            assert_eq!(
                timeline.min_exercise_days(Span::Months(first, last)),
                days,
                "{first:?} {last:?}"
            );
        }
        // A year always needs the same, even with a single settled month.
        assert_eq!(on(2026, 5, 10).min_exercise_days(Period::Year(2026)), 90);
    }

    #[test]
    fn other_pages_open_in_the_smallest_period_with_the_range() {
        for (first, last, period) in [
            ((2025, 3), (2025, 7), Period::Year(2025)),
            ((2024, 11), (2025, 2), Period::Legislature(57)),
            ((2027, 1), (2027, 1), Period::Legislature(57)),
            ((2027, 2), (2027, 3), Period::Year(2027)),
        ] {
            assert_eq!(Span::Months(first, last).period(), period);
        }
    }
}
