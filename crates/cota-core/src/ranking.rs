use std::cmp::Ordering;

use crate::quota::MONTH_UNITS;

/// The fewest days in office a deputy needs to be compared with others, except in a range of months
/// that has fewer: see [`Timeline::min_exercise_days`](crate::timeline::Timeline::min_exercise_days).
pub const MIN_EXERCISE_DAYS: i64 = 90;

/// What a person did in a period made only of settled months.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeriodUse {
    pub deputy_id: i32,
    pub exercise_days: i64,
    /// Sum of [`month_units`](crate::quota::month_units).
    pub month_units: i64,
    pub base_quota_cents: i64,
    pub used_cents: i64,
}

impl PeriodUse {
    /// Whether the person was a deputy in the period. Some only settle expenses of older mandates.
    #[must_use]
    pub fn is_deputy(&self) -> bool {
        self.exercise_days > 0
    }

    /// Whether the person may be ranked and count towards the group's statistics.
    #[must_use]
    pub fn is_eligible(&self, min_days: i64) -> bool {
        self.exercise_days >= min_days
    }

    /// The part of the base quota in use, in tenths of a percentage point, rounded half away from
    /// zero. Someone without a base quota has none.
    #[must_use]
    pub fn share_tenths(&self) -> Option<i64> {
        share_tenths(self.used_cents, self.base_quota_cents)
    }

    /// The total divided by the months in office, rounded half away from zero.
    #[must_use]
    pub fn monthly_average_cents(&self) -> Option<i64> {
        if self.month_units == 0 {
            return None;
        }
        let units = i128::from(self.month_units);
        let total = i128::from(self.used_cents) * i128::from(MONTH_UNITS);
        let average = (2 * total.abs() + units) / (2 * units) * total.signum();

        i64::try_from(average).ok()
    }
}

/// A part of a positive whole in tenths of a percentage point, rounded half away from zero.
#[must_use]
pub fn share_tenths(part: i64, whole: i64) -> Option<i64> {
    if whole <= 0 {
        return None;
    }
    let (part, whole) = (i128::from(part) * 1000, i128::from(whole));

    i64::try_from((2 * part.abs() + whole) / (2 * whole) * part.signum()).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    QuotaShare,
    TotalUsed,
    MonthlyAverage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    HighestUse,
    LowestUse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub deputy_id: i32,
    pub position: usize,
}

/// Ranks who is eligible. Exact ties share a position, and the next one is skipped: 1, 2, 2, 4.
#[must_use]
pub fn rank(people: &[PeriodUse], measure: Measure, direction: Direction, min_days: i64) -> Vec<Position> {
    let mut eligible: Vec<_> = people.iter().filter(|person| person.is_eligible(min_days)).collect();
    let compare = |left: &PeriodUse, right: &PeriodUse| match direction {
        Direction::HighestUse => compare(right, left, measure),
        Direction::LowestUse => compare(left, right, measure),
    };
    eligible.sort_by(|left, right| compare(left, right).then(left.deputy_id.cmp(&right.deputy_id)));

    let mut positions: Vec<Position> = Vec::with_capacity(eligible.len());
    for (index, person) in eligible.iter().enumerate() {
        let position = match index.checked_sub(1) {
            Some(previous) if compare(eligible[previous], person).is_eq() => positions[previous].position,
            _ => index + 1,
        };
        positions.push(Position {
            deputy_id: person.deputy_id,
            position,
        });
    }

    positions
}

fn compare(left: &PeriodUse, right: &PeriodUse, measure: Measure) -> Ordering {
    match measure {
        Measure::QuotaShare => compare_fractions(left, right, |person| person.base_quota_cents),
        Measure::TotalUsed => left.used_cents.cmp(&right.used_cents),
        Measure::MonthlyAverage => compare_fractions(left, right, |person| person.month_units),
    }
}

/// Compares two divisions of the total without doing them, so nothing is rounded.
fn compare_fractions(left: &PeriodUse, right: &PeriodUse, divisor: impl Fn(&PeriodUse) -> i64) -> Ordering {
    let left_product = i128::from(left.used_cents) * i128::from(divisor(right));
    let right_product = i128::from(right.used_cents) * i128::from(divisor(left));

    left_product.cmp(&right_product)
}

#[cfg(test)]
mod tests {
    use super::{Direction, MIN_EXERCISE_DAYS, Measure, PeriodUse, rank, share_tenths};
    use crate::quota::MONTH_UNITS;

    fn person(deputy_id: i32, exercise_days: i64, base_quota_cents: i64, used_cents: i64) -> PeriodUse {
        PeriodUse {
            deputy_id,
            exercise_days,
            month_units: exercise_days * MONTH_UNITS / 30,
            base_quota_cents,
            used_cents,
        }
    }

    fn positions(people: &[PeriodUse], measure: Measure, direction: Direction) -> Vec<(i32, usize)> {
        rank(people, measure, direction, MIN_EXERCISE_DAYS)
            .iter()
            .map(|position| (position.deputy_id, position.position))
            .collect()
    }

    #[test]
    fn ninety_days_are_needed() {
        let people = [person(1, 89, 1000, 900), person(2, 90, 1000, 100)];

        assert_eq!(positions(&people, Measure::QuotaShare, Direction::HighestUse), [(2, 1)]);
    }

    #[test]
    fn a_shorter_range_needs_fewer_days() {
        let people = [person(1, 29, 1000, 900), person(2, 30, 1000, 100)];
        let ranked = rank(&people, Measure::TotalUsed, Direction::HighestUse, 30);

        assert_eq!(ranked.len(), 1);
        assert_eq!((ranked[0].deputy_id, ranked[0].position), (2, 1));
    }

    #[test]
    fn people_who_were_not_deputies_are_never_counted_or_compared() {
        let people = [
            person(1, 0, 0, -5000),
            person(2, 0, 0, 90_000),
            person(3, 89, 1000, 10),
            person(4, 365, 1000, 10),
        ];

        assert_eq!(people.iter().filter(|person| person.is_deputy()).count(), 2);
        assert_eq!(
            people
                .iter()
                .filter(|person| person.is_eligible(MIN_EXERCISE_DAYS))
                .count(),
            1
        );
        assert_eq!(people[0].monthly_average_cents(), None);
        for measure in [Measure::QuotaShare, Measure::TotalUsed, Measure::MonthlyAverage] {
            for direction in [Direction::HighestUse, Direction::LowestUse] {
                assert_eq!(positions(&people, measure, direction), [(4, 1)]);
            }
        }
    }

    #[test]
    fn exact_ties_share_a_position_in_both_directions() {
        let people = [
            person(1, 365, 3000, 1000), // a third
            person(2, 365, 1000, 1200), // above 100%
            person(3, 365, 6000, 2000), // a third
            person(4, 365, 1000, 0),
            person(5, 365, 1000, -10),
        ];

        assert_eq!(
            positions(&people, Measure::QuotaShare, Direction::HighestUse),
            [(2, 1), (1, 2), (3, 2), (4, 4), (5, 5)]
        );
        assert_eq!(
            positions(&people, Measure::QuotaShare, Direction::LowestUse),
            [(5, 1), (4, 2), (1, 3), (3, 3), (2, 5)]
        );
    }

    #[test]
    fn shares_that_look_equal_when_rounded_are_told_apart() {
        let people = [
            person(1, 365, 57_894_684, 57_894_682),
            person(2, 365, 57_894_684, 57_894_683),
        ];

        assert_eq!(
            positions(&people, Measure::QuotaShare, Direction::HighestUse),
            [(2, 1), (1, 2)]
        );
    }

    #[test]
    fn shares_are_rounded_only_to_be_shown() {
        for (part, whole, tenths) in [
            (0, 1000, Some(0)),
            (37_360_000, 12 * 4_130_086, Some(754)), // the example of the specification
            (100_049, 100_000, Some(1000)),          // still shown as 100.0%
            (100_050, 100_000, Some(1001)),
            (-50, 100_000, Some(-1)),
            (-49, 100_000, Some(0)),
            (10, 0, None),
            (10, -5, None),
        ] {
            assert_eq!(share_tenths(part, whole), tenths, "{part} of {whole}");
        }
        assert_eq!(person(1, 0, 0, 500).share_tenths(), None);
    }

    #[test]
    fn totals_and_averages_have_their_own_order() {
        let people = [person(1, 360, 1000, 2400), person(2, 90, 1000, 900)];

        assert_eq!(
            positions(&people, Measure::TotalUsed, Direction::HighestUse),
            [(1, 1), (2, 2)]
        );
        assert_eq!(
            positions(&people, Measure::MonthlyAverage, Direction::HighestUse),
            [(2, 1), (1, 2)]
        );
        assert_eq!(people[0].monthly_average_cents(), Some(200));
        assert_eq!(person(3, 90, 1000, -500).monthly_average_cents(), Some(-167));
    }
}
