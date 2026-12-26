use std::fmt;

/// How long after the end of a month the invoices may still be sent.
pub const SETTLED_AFTER_DAYS: i64 = 90;

/// A calendar date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    #[must_use]
    pub fn first_of_month(year: i32, month: u8) -> Self {
        Self::new(year, month, 1)
    }

    #[must_use]
    pub fn last_of_month(year: i32, month: u8) -> Self {
        Self::new(year, month, days_in_month(year, month))
    }

    #[must_use]
    pub fn next(self) -> Self {
        if self.day < days_in_month(self.year, self.month) {
            return Self::new(self.year, self.month, self.day + 1);
        }
        let (year, month) = next_month(self.year, self.month);

        Self::first_of_month(year, month)
    }

    #[must_use]
    pub fn previous(self) -> Self {
        match (self.month, self.day) {
            (1, 1) => Self::new(self.year - 1, 12, 31),
            (month, 1) => Self::last_of_month(self.year, month - 1),
            (month, day) => Self::new(self.year, month, day - 1),
        }
    }

    /// Days since 1970-01-01, in the Gregorian calendar.
    fn days(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month = (i64::from(self.month) + 9) % 12; // March is 0, so leap days come last.
        let day_of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;

        era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
    }
}

#[must_use]
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[must_use]
pub fn next_month(year: i32, month: u8) -> (i32, u8) {
    if month == 12 { (year + 1, 1) } else { (year, month + 1) }
}

/// Every month from the first to the last, both included.
pub fn months(first: (i32, u8), last: (i32, u8)) -> impl Iterator<Item = (i32, u8)> {
    std::iter::successors(Some(first), |(year, month)| Some(next_month(*year, *month)))
        .take_while(move |month| *month <= last)
}

/// The days from the start of a month to the end of another one.
#[must_use]
pub fn days_between(first: (i32, u8), last: (i32, u8)) -> i64 {
    months(first, last)
        .map(|(year, month)| i64::from(days_in_month(year, month)))
        .sum()
}

/// The first and the last day of a legislature.
#[must_use]
pub fn legislature_days(legislature: i32) -> (Date, Date) {
    let year = 2023 + (legislature - 57) * 4;

    (Date::new(year, 2, 1), Date::new(year + 4, 1, 31))
}

impl fmt::Display for Date {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The legislature an expense month belongs to. Each one lasts 48 months, from February.
#[must_use]
pub fn legislature(year: i32, month: u8) -> i32 {
    let months = (year - 2023) * 12 + i32::from(month) - 2;

    57 + months.div_euclid(48)
}

/// Whether 90 days have passed since the month's last day, so its expenses are no longer expected
/// to change.
#[must_use]
pub fn is_settled(year: i32, month: u8, today: Date) -> bool {
    let last_day = Date::last_of_month(year, month).days();

    today.days() - last_day >= SETTLED_AFTER_DAYS
}

/// The most recent settled month.
#[must_use]
pub fn last_settled_month(today: Date) -> (i32, u8) {
    let mut last = Date::first_of_month(today.year, today.month);
    while !is_settled(last.year, last.month, today) {
        last = last.previous();
        last = Date::first_of_month(last.year, last.month);
    }

    (last.year, last.month)
}

/// Whether every month of the year is settled.
#[must_use]
pub fn is_closed(year: i32, today: Date) -> bool {
    is_settled(year, 12, today)
}

#[cfg(test)]
mod tests {
    use super::{
        Date, days_in_month, is_closed, is_settled, last_settled_month, legislature, legislature_days, months,
    };

    #[test]
    fn legislatures_start_in_february() {
        assert_eq!(legislature(2023, 1), 56);
        assert_eq!(legislature(2023, 2), 57);
        assert_eq!(legislature(2027, 1), 57);
        assert_eq!(legislature(2027, 2), 58);
        assert_eq!(legislature(2019, 2), 56);
        assert_eq!(legislature(2019, 1), 55);
    }

    #[test]
    fn months_settle_ninety_days_after_they_end() {
        let today = Date::new(2026, 12, 23);

        assert!(is_settled(2026, 8, today));
        assert!(!is_settled(2026, 9, today));
        assert!(!is_settled(2026, 9, Date::new(2026, 12, 28)));
        assert!(is_settled(2026, 9, Date::new(2026, 12, 29)));
    }

    #[test]
    fn a_year_closes_with_its_december() {
        assert!(!is_closed(2025, Date::new(2026, 3, 30)));
        assert!(is_closed(2025, Date::new(2026, 3, 31)));
        // 29 February brings the date forward by a day.
        assert!(!is_closed(2027, Date::new(2028, 3, 29)));
        assert!(is_closed(2027, Date::new(2028, 3, 30)));
    }

    #[test]
    fn days_are_counted_from_1970() {
        assert_eq!(Date::new(1970, 1, 1).days(), 0);
        assert_eq!(Date::new(2000, 3, 1).days(), 11_017);
        assert_eq!(Date::new(2026, 12, 23).days(), 20_810);
    }

    #[test]
    fn the_last_settled_month_moves_with_the_days() {
        assert_eq!(last_settled_month(Date::new(2026, 12, 28)), (2026, 8));
        assert_eq!(last_settled_month(Date::new(2026, 12, 29)), (2026, 9));
        assert_eq!(last_settled_month(Date::new(2027, 1, 28)), (2026, 9));
    }

    #[test]
    fn months_have_their_own_lengths() {
        let lengths: Vec<_> = months((2023, 12), (2024, 4))
            .map(|(year, month)| days_in_month(year, month))
            .collect();

        assert_eq!(lengths, [31, 31, 29, 31, 30]);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn neighbouring_days_cross_months_and_years() {
        for (day, next) in [
            (Date::new(2024, 2, 28), Date::new(2024, 2, 29)),
            (Date::new(2024, 2, 29), Date::new(2024, 3, 1)),
            (Date::new(2024, 12, 31), Date::new(2025, 1, 1)),
        ] {
            assert_eq!(day.next(), next);
            assert_eq!(next.previous(), day);
        }
        assert_eq!(Date::new(2024, 2, 9).to_string(), "2024-02-09");
    }

    #[test]
    fn a_legislature_lasts_four_years() {
        assert_eq!(legislature_days(57), (Date::new(2023, 2, 1), Date::new(2027, 1, 31)));
        assert_eq!(legislature_days(58), (Date::new(2027, 2, 1), Date::new(2031, 1, 31)));
    }
}
