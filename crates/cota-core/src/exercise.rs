//! When a deputy held the seat, from the events the Chamber publishes.

use crate::period::{Date, days_in_month, legislature_days};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Situation {
    Summoned,
    Leave,
    Substitute,
    Vacancy,
    Suspended,
    EndOfTerm,
    /// The last one, because a deputy who enters at the time of another event stays in office.
    InExercise,
}

impl Situation {
    /// Reads the Chamber's own word, or returns `None` for one the rules don't describe.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "Exercício" => Self::InExercise,
            "CONVOCADO" => Self::Summoned,
            "Licença" => Self::Leave,
            "SUPLENCIA" => Self::Substitute,
            "VACANCIA" => Self::Vacancy,
            "SUSPENSO" => Self::Suspended,
            "FIM_MANDATO" => Self::EndOfTerm,
            _ => return None,
        })
    }
}

/// The fields are in the order events are sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
    pub date: Date,
    pub minute_of_day: u16,
    pub situation: Situation,
    /// The Chamber keeps the quota during this leave unless it calls a substitute.
    pub is_health_leave: bool,
}

/// A stretch of days in office.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    pub first_day: Date,
    /// The last day that counts towards the quota, or `None` while the deputy is in office.
    pub last_day: Option<Date>,
    /// The day the seat went to someone else. The end of the legislature isn't one.
    pub left_on: Option<Date>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exercise {
    pub terms: Vec<Term>,
    /// Health leaves that started in office. They need checking, because the Chamber's data doesn't
    /// say whether a substitute was called.
    pub health_leaves: Vec<Date>,
}

impl Exercise {
    /// Forgets what comes after a day, when nothing is known about it.
    pub fn end_on(&mut self, day: Date) {
        self.terms.retain(|term| term.first_day <= day);
        for term in &mut self.terms {
            term.last_day = Some(term.last_day.map_or(day, |last_day| last_day.min(day)));
        }
    }
}

/// The terms of a deputy in a legislature, given its events in any order.
#[must_use]
pub fn exercise(legislature: i32, events: &[Event]) -> Exercise {
    let mut events = events.to_vec();
    events.sort_unstable();

    let mut exercise = Exercise::default();
    let mut entered_on = None;
    for event in events {
        match (event.situation, entered_on) {
            (Situation::InExercise, None) => entered_on = Some(event.date),
            (Situation::InExercise | Situation::Summoned, _) | (_, None) => {}
            (Situation::Leave, Some(_)) if event.is_health_leave => exercise.health_leaves.push(event.date),
            (situation, Some(first_day)) => {
                exercise
                    .terms
                    .extend(closed_term(legislature, first_day, event.date, situation));
                entered_on = None;
            }
        }
    }
    exercise
        .terms
        .extend(entered_on.and_then(|first_day| open_term(legislature, first_day)));

    exercise
}

fn closed_term(legislature: i32, first_day: Date, left_on: Date, situation: Situation) -> Option<Term> {
    let (start, end) = legislature_days(legislature);
    let last_day = if situation == Situation::Suspended {
        left_on.previous()
    } else {
        left_on
    };
    let term = Term {
        first_day: first_day.max(start),
        last_day: Some(last_day.min(end)),
        left_on: (left_on < end).then_some(left_on),
    };

    (term.first_day <= last_day.min(end)).then_some(term)
}

fn open_term(legislature: i32, first_day: Date) -> Option<Term> {
    let (start, end) = legislature_days(legislature);

    (first_day <= end).then_some(Term {
        first_day: first_day.max(start),
        last_day: None,
        left_on: None,
    })
}

/// The days in office in a month, given the terms of the month's own legislature. An open term
/// counts until the month ends, and a day in two terms counts once.
#[must_use]
pub fn exercise_days(terms: &[Term], year: i32, month: u8) -> u8 {
    let days = (1..=days_in_month(year, month)).filter(|day| {
        let date = Date::new(year, month, *day);

        terms
            .iter()
            .any(|term| term.first_day <= date && term.last_day.is_none_or(|last_day| date <= last_day))
    });

    days.count() as u8
}

/// Whether the deputy still held the seat when the day ended. Unlike the quota, this never counts a
/// seat twice on the day it changes hands.
#[must_use]
pub fn holds_seat(terms: &[Term], date: Date) -> bool {
    terms.iter().any(|term| {
        term.first_day <= date
            && term.last_day.is_none_or(|last_day| date <= last_day)
            && term.left_on.is_none_or(|left_on| date < left_on)
    })
}

#[cfg(test)]
mod tests {
    use super::{Event, Exercise, Situation, exercise, exercise_days, holds_seat};
    use crate::period::Date;

    fn date(text: &str) -> Date {
        let mut parts = text.split('-').map(|part| part.parse::<i32>().unwrap());
        let (year, month, day) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());

        Date::new(year, month as u8, day as u8)
    }

    /// Events such as `("2023-02-01", "Exercício")`, all at noon.
    fn read(events: &[(&str, &str)]) -> Exercise {
        let events: Vec<_> = events
            .iter()
            .map(|(day, situation)| Event {
                date: date(day),
                minute_of_day: 720,
                situation: Situation::parse(situation).unwrap(),
                is_health_leave: false,
            })
            .collect();

        exercise(57, &events)
    }

    fn terms(events: &[(&str, &str)]) -> Vec<(Date, Option<Date>)> {
        read(events)
            .terms
            .iter()
            .map(|term| (term.first_day, term.last_day))
            .collect()
    }

    #[test]
    fn nothing_counts_after_the_last_known_day() {
        let mut exercise = read(&[
            ("2023-02-01", "Exercício"),
            ("2023-05-10", "Licença"),
            ("2023-06-01", "Exercício"),
        ]);
        exercise.end_on(date("2023-06-03"));
        assert_eq!(exercise.terms[0].last_day, Some(date("2023-05-10")));
        assert_eq!(exercise.terms[1].last_day, Some(date("2023-06-03")));
        assert_eq!(exercise_days(&exercise.terms, 2023, 6), 3);
        assert!(!holds_seat(&exercise.terms, date("2023-06-04")));

        exercise.end_on(date("2023-05-31"));
        assert_eq!(exercise.terms.len(), 1);
    }

    #[test]
    fn unknown_situations_are_not_guessed() {
        for text in ["Afastado", "exercício", "Convocado", ""] {
            assert_eq!(Situation::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_term_lasts_until_the_day_the_deputy_leaves() {
        for exit in ["Licença", "SUPLENCIA", "VACANCIA", "FIM_MANDATO"] {
            assert_eq!(
                terms(&[("2023-02-01", "Exercício"), ("2023-05-10", exit)]),
                [(date("2023-02-01"), Some(date("2023-05-10")))],
                "{exit}"
            );
        }
    }

    #[test]
    fn a_deputy_may_have_several_terms_and_the_last_may_be_open() {
        assert_eq!(
            terms(&[
                ("2024-01-10", "Exercício"),
                ("2023-02-01", "Exercício"),
                ("2023-03-01", "Exercício"),
                ("2023-05-10", "Licença"),
                ("2023-06-10", "Licença"),
            ]),
            [
                (date("2023-02-01"), Some(date("2023-05-10"))),
                (date("2024-01-10"), None),
            ]
        );
    }

    #[test]
    fn being_summoned_changes_nothing() {
        assert!(terms(&[("2023-02-01", "CONVOCADO")]).is_empty());
        // At the same time, the entry comes last, whatever the order the Chamber sends...
        for events in [
            [("2023-04-03", "Exercício"), ("2023-04-03", "CONVOCADO")],
            [("2023-04-03", "CONVOCADO"), ("2023-04-03", "Exercício")],
        ] {
            assert_eq!(terms(&events), [(date("2023-04-03"), None)]);
        }
        assert_eq!(
            terms(&[("2023-04-03", "Exercício"), ("2023-04-03", "SUPLENCIA")]),
            [(date("2023-04-03"), None)]
        );
    }

    #[test]
    fn the_day_a_suspension_starts_does_not_count() {
        let suspended = read(&[
            ("2023-02-01", "Exercício"),
            ("2023-02-11", "SUSPENSO"),
            ("2023-02-21", "Exercício"),
        ]);

        assert_eq!(exercise_days(&suspended.terms, 2023, 2), 10 + 8);
        assert_eq!(suspended.terms[0].last_day, Some(date("2023-02-10")));
    }

    #[test]
    fn leaving_and_returning_on_the_same_day_counts_one_day() {
        let deputy = read(&[
            ("2023-04-01", "Exercício"),
            ("2023-04-10", "Licença"),
            ("2023-04-10", "Exercício"),
        ]);
        assert_eq!(exercise_days(&deputy.terms, 2023, 4), 30);

        let mut events = [
            ("2023-04-01", 600, Situation::InExercise),
            ("2023-04-10", 600, Situation::Leave),
            ("2023-04-10", 700, Situation::InExercise),
            ("2023-04-12", 600, Situation::Vacancy),
        ]
        .map(|(day, minute_of_day, situation)| Event {
            date: date(day),
            minute_of_day,
            situation,
            is_health_leave: false,
        });
        events.reverse();
        let deputy = exercise(57, &events);
        assert_eq!(deputy.terms.len(), 2);
        assert_eq!(exercise_days(&deputy.terms, 2023, 4), 12);
    }

    #[test]
    fn terms_never_leave_the_legislature() {
        assert_eq!(
            terms(&[("2023-01-15", "Exercício"), ("2027-02-01", "FIM_MANDATO")]),
            [(date("2023-02-01"), Some(date("2027-01-31")))]
        );
        assert!(terms(&[("2023-01-10", "Exercício"), ("2023-01-20", "VACANCIA")]).is_empty());
        assert!(terms(&[("2027-02-01", "Exercício")]).is_empty());
    }

    #[test]
    fn a_health_leave_that_starts_in_office_keeps_the_term_open() {
        let leave = |day: &str| Event {
            date: date(day),
            minute_of_day: 0,
            situation: Situation::Leave,
            is_health_leave: true,
        };
        let entry = Event {
            situation: Situation::InExercise,
            is_health_leave: false,
            ..leave("2023-02-01")
        };

        let in_office = exercise(57, &[entry, leave("2023-05-10")]);
        assert_eq!(in_office.terms[0].last_day, None);
        assert_eq!(in_office.health_leaves, [date("2023-05-10")]);

        assert_eq!(exercise(57, &[leave("2023-05-10")]), Exercise::default());
    }

    #[test]
    fn an_open_term_counts_until_the_month_ends() {
        let open = read(&[("2024-02-10", "Exercício")]).terms;

        assert_eq!(exercise_days(&open, 2024, 1), 0);
        assert_eq!(exercise_days(&open, 2024, 2), 20);
        assert_eq!(exercise_days(&open, 2024, 3), 31);
        assert_eq!(exercise_days(&open, 2024, 4), 30);
        assert_eq!(exercise_days(&open, 2025, 2), 28);
    }

    #[test]
    fn a_seat_is_never_held_twice_on_the_day_it_changes_hands() {
        let leaving = read(&[("2023-02-01", "Exercício"), ("2023-05-10", "Licença")]).terms;
        let entering = read(&[("2023-05-10", "Exercício")]).terms;

        assert!(holds_seat(&leaving, date("2023-05-09")));
        assert!(!holds_seat(&leaving, date("2023-05-10")));
        assert!(holds_seat(&entering, date("2023-05-10")));
        assert_eq!(exercise_days(&leaving, 2023, 5), 10);

        // Nobody takes over on the legislature's last day.
        let last = read(&[("2023-02-01", "Exercício"), ("2027-01-31", "FIM_MANDATO")]).terms;
        assert!(holds_seat(&last, date("2027-01-31")));
        assert!(!holds_seat(&last, date("2027-02-01")));
    }
}
