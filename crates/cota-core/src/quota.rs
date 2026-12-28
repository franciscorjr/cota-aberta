use crate::period::{Date, days_in_month};
use crate::timeline::Month;

/// Divisible by the length of every month, so that fractions of months add up exactly.
pub const MONTH_UNITS: i64 = 420 * 29 * 31;

/// The monthly quota of a state while a table is in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthlyQuota {
    pub state: String,
    pub monthly_cents: i64,
    pub valid_from: Date,
    pub valid_until: Option<Date>,
}

/// The quota in force in a month. There is no fallback to an older table.
#[must_use]
pub fn monthly_cents(quotas: &[MonthlyQuota], state: &str, year: i32, month: u8) -> Option<i64> {
    let (first_day, last_day) = (Date::first_of_month(year, month), Date::last_of_month(year, month));

    quotas
        .iter()
        .find(|quota| {
            quota.state == state
                && quota.valid_from <= first_day
                && quota.valid_until.is_none_or(|valid_until| last_day <= valid_until)
        })
        .map(|quota| quota.monthly_cents)
}

/// The last whole month with a quota, or `None` while the newest table has no end. A month without one
/// before it isn't seen here: it is an error, and not the end of the tables.
#[must_use]
pub fn covered_until(quotas: &[MonthlyQuota]) -> Option<Month> {
    let ends: Option<Vec<Date>> = quotas.iter().map(|quota| quota.valid_until).collect();
    let end = ends?.into_iter().max()?;
    let is_whole = end == Date::last_of_month(end.year, end.month);
    let last = if is_whole {
        end
    } else {
        Date::first_of_month(end.year, end.month).previous()
    };

    Some((last.year, last.month))
}

/// Rounds half up, using integers only.
#[must_use]
pub fn prorated_cents(monthly_cents: i64, exercise_days: i64, days_in_month: i64) -> i64 {
    (2 * monthly_cents * exercise_days + days_in_month) / (2 * days_in_month)
}

/// The part of a month in office, in units of which a whole month has [`MONTH_UNITS`].
#[must_use]
pub fn month_units(exercise_days: u8, year: i32, month: u8) -> i64 {
    i64::from(exercise_days) * (MONTH_UNITS / i64::from(days_in_month(year, month)))
}

#[cfg(test)]
mod tests {
    use super::{MONTH_UNITS, MonthlyQuota, covered_until, month_units, monthly_cents, prorated_cents};
    use crate::period::Date;

    fn quotas() -> Vec<MonthlyQuota> {
        vec![
            MonthlyQuota {
                state: "GO".into(),
                monthly_cents: 4_130_086,
                valid_from: Date::new(2023, 2, 1),
                valid_until: Some(Date::new(2026, 2, 28)),
            },
            MonthlyQuota {
                state: "GO".into(),
                monthly_cents: 4_697_973,
                valid_from: Date::new(2026, 3, 1),
                valid_until: Some(Date::new(2026, 12, 31)),
            },
        ]
    }

    #[test]
    fn each_month_uses_the_table_in_force() {
        let quotas = quotas();

        assert_eq!(monthly_cents(&quotas, "GO", 2026, 2), Some(4_130_086));
        assert_eq!(monthly_cents(&quotas, "GO", 2026, 3), Some(4_697_973));
    }

    #[test]
    fn a_month_without_a_table_has_no_quota() {
        let quotas = quotas();

        assert_eq!(monthly_cents(&quotas, "GO", 2023, 1), None);
        assert_eq!(monthly_cents(&quotas, "GO", 2027, 1), None);
        assert_eq!(monthly_cents(&quotas, "SP", 2026, 2), None);
    }

    #[test]
    fn the_tables_end_with_the_last_whole_month_of_the_newest() {
        let mut quotas = quotas();
        assert_eq!(covered_until(&quotas), Some((2026, 12)));

        quotas[1].valid_until = Some(Date::new(2027, 1, 30));
        assert_eq!(covered_until(&quotas), Some((2026, 12)));

        // One state is behind the others, which is an incomplete table.
        quotas.push(MonthlyQuota {
            state: "SP".into(),
            valid_until: Some(Date::new(2027, 1, 31)),
            ..quotas[1].clone()
        });
        assert_eq!(covered_until(&quotas), Some((2027, 1)));

        quotas[1].valid_until = None;
        assert_eq!(covered_until(&quotas), None);
    }

    #[test]
    fn partial_months_are_prorated_and_rounded_half_up() {
        for days in [28, 29, 30, 31] {
            assert_eq!(prorated_cents(4_130_086, days, days), 4_130_086);
            assert_eq!(prorated_cents(4_130_086, 0, days), 0);
        }
        assert_eq!(prorated_cents(100, 1, 28), 4); // 3.57
        assert_eq!(prorated_cents(100, 1, 30), 3); // 3.33
        assert_eq!(prorated_cents(15, 1, 30), 1); // 0.50
        assert_eq!(prorated_cents(14, 1, 30), 0); // 0.47
        assert_eq!(prorated_cents(4_130_086, 14, 29), 1_993_835); // 1,993,834.62
    }

    #[test]
    fn fractions_of_months_add_up_exactly() {
        for (year, month, days) in [(2023, 2, 28), (2024, 2, 29), (2024, 4, 30), (2024, 5, 31)] {
            assert_eq!(MONTH_UNITS % i64::from(days), 0);
            assert_eq!(month_units(days, year, month), MONTH_UNITS);
        }
        assert_eq!(month_units(15, 2024, 4) * 2, MONTH_UNITS);
    }
}
