const SETTLED_AFTER_DAYS: i64 = 90;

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
    let next_month = if month == 12 {
        Date::new(year + 1, 1, 1)
    } else {
        Date::new(year, month + 1, 1)
    };
    let last_day = next_month.days() - 1;

    today.days() - last_day >= SETTLED_AFTER_DAYS
}

/// Whether every month of the year is settled.
#[must_use]
pub fn is_closed(year: i32, today: Date) -> bool {
    is_settled(year, 12, today)
}

#[cfg(test)]
mod tests {
    use super::{Date, is_closed, is_settled, legislature};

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
}
