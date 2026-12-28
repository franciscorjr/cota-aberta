use std::collections::{BTreeMap, BTreeSet};

use cota_core::exercise::{self, Exercise};
use cota_core::period::{self, Date, legislature_days};
use laravel::db;
use laravel::time::civil::{self, DateTime};

use super::content::{Deputy, Event, Registry};
use super::errors::RegistryError;
use super::parts::FIRST_LEGISLATURE;
use crate::services::ingestion::runs::Alert;

/// The Chamber has 513 seats. A few may be empty, or change hands, on any day.
const MIN_SEATS_HELD: usize = 495;
const MAX_SEATS_HELD: usize = 516;
const MISSING: &str = "deputies of the published version are missing: ";
const SEATS: &str = "deputies were in office on";

/// The days in office of each deputy, year and month, without the months that have none.
pub type ExerciseDays = BTreeMap<(i32, i32, u8), u8>;

/// What the version on the air says about the deputies.
#[derive(Debug)]
pub struct Published {
    pub deputies: BTreeSet<i32>,
    pub settled_until: Option<(i32, u8)>,
    /// Only of the settled months.
    pub settled_days: ExerciseDays,
}

/// The exercise of every deputy in each legislature.
pub type Exercises = BTreeMap<(i32, i32), Exercise>;

/// The registry of the version on the air, or `None` if it was published without one.
pub async fn published() -> laravel::Result<Option<Published>> {
    #[derive(db::FromRow)]
    struct Current {
        id: i64,
        registry_import_id: i64,
        settled_until: Option<civil::Date>,
    }

    let current: Option<Current> = db::query!(
        "SELECT id, registry_import_id, settled_until FROM snapshots
         WHERE id = (SELECT snapshot_id FROM current_snapshot) AND registry_import_id IS NOT NULL"
    )
    .select_one_as()
    .await?;
    let Some(Current {
        id,
        registry_import_id,
        settled_until,
    }) = current
    else {
        return Ok(None);
    };

    let deputies: Vec<i32> =
        db::query!("SELECT deputy_id FROM deputies WHERE registry_import_id = {registry_import_id}")
            .select_as()
            .await?;
    let days: Vec<(i32, i16, i16, i16)> = db::query!(
        "SELECT deputy_id, year, month, exercise_days FROM deputy_months
         WHERE snapshot_id = {id} AND exercise_days > 0 AND make_date(year, month, 1) <= {settled_until}"
    )
    .select_as()
    .await?;

    Ok(Some(Published {
        deputies: deputies.into_iter().collect(),
        settled_until: settled_until.map(|date| (i32::from(date.year()), date.month() as u8)),
        settled_days: days
            .into_iter()
            .map(|(deputy_id, year, month, days)| ((deputy_id, i32::from(year), month as u8), days as u8))
            .collect(),
    }))
}

/// Checks the registry as a whole and returns what is worth looking at in one that may be published.
pub fn check(registry: &Registry, today: Date, published: Option<&Published>) -> Result<Vec<Alert>, RegistryError> {
    let exercises = exercises(registry)?;
    check_identities(registry)?;
    if let Some(published) = published {
        check_missing(registry, published)?;
    }
    let mut alerts = Vec::from_iter(check_seats(&exercises, today)?);
    let legislature = period::legislature(today.year, today.month);
    if !registry
        .deputies
        .iter()
        .any(|deputy| deputy.listed.iter().any(|row| row.legislature == legislature))
    {
        alerts.push(Alert::EmptyList { legislature });
    }
    let health_leaves = exercises
        .iter()
        .filter(|(_, exercise)| !exercise.health_leaves.is_empty());
    let deputies: BTreeSet<i32> = health_leaves.map(|((deputy_id, _), _)| *deputy_id).collect();
    if !deputies.is_empty() {
        alerts.push(Alert::HealthLeave {
            deputies: deputies.into_iter().collect(),
        });
    }
    let deputies = published.map(|published| changed_deputies(&exercises, published));
    if let Some(deputies) = deputies.filter(|deputies| !deputies.is_empty()) {
        alerts.push(Alert::SettledDaysChanged { deputies });
    }

    Ok(alerts)
}

fn exercises(registry: &Registry) -> Result<Exercises, RegistryError> {
    let mut exercises = Exercises::new();
    for deputy in &registry.deputies {
        for legislature in deputy.legislatures() {
            exercises.insert((deputy.id, legislature), deputy.exercise(legislature)?);
        }
    }

    Ok(exercises)
}

/// The exercise of every deputy, from the events of a stored registry.
pub async fn stored_exercises(registry_import_id: i64) -> laravel::Result<Exercises> {
    #[derive(db::FromRow)]
    struct Row {
        deputy_id: i32,
        legislature: i32,
        occurred_at: DateTime,
        situation: Option<String>,
        description: Option<String>,
        party: String,
        state: String,
        last_listed_on: Option<civil::Date>,
    }

    let rows: Vec<Row> = db::query!(
        "SELECT deputy_id, legislature, occurred_at, situation, description, party, state, last_listed_on
         FROM deputy_events JOIN deputies USING (registry_import_id, deputy_id)
         WHERE registry_import_id = {registry_import_id} ORDER BY deputy_id, position"
    )
    .select_as()
    .await?;
    let mut deputies: BTreeMap<i32, (Option<civil::Date>, Vec<Event>)> = BTreeMap::new();
    for row in rows {
        let deputy = deputies.entry(row.deputy_id).or_default();
        deputy.0 = row.last_listed_on;
        deputy.1.push(Event {
            legislature: row.legislature,
            occurred_at: row.occurred_at,
            situation: row.situation,
            condition: None,
            description: row.description,
            name: None,
            party: row.party,
            state: Some(row.state),
        });
    }
    let deputies = deputies
        .into_iter()
        .map(|(id, (last_listed_on, events))| Deputy {
            id,
            listed: Vec::new(),
            events,
            roles: Vec::new(),
            last_listed_on,
        })
        .collect();

    Ok(exercises(&Registry { deputies })?)
}

fn check_identities(registry: &Registry) -> Result<(), RegistryError> {
    // Who isn't listed anymore was already checked when they were...
    for deputy in registry
        .deputies
        .iter()
        .filter(|deputy| deputy.last_listed_on.is_none())
    {
        let rejected = |problem: &str| RegistryError::Rejected(format!("deputy {} has {problem}", deputy.id));
        if deputy.name().is_none() {
            return Err(rejected("no name"));
        }
        for legislature in deputy.legislatures() {
            let states = deputy.states(legislature);
            if states.contains(&None) {
                return Err(rejected("no state"));
            }
            if states.len() > 1 {
                return Err(rejected("more than one state in a legislature"));
            }
        }
    }

    Ok(())
}

fn check_missing(registry: &Registry, published: &Published) -> Result<(), RegistryError> {
    let deputies: BTreeSet<i32> = registry.deputies.iter().map(|deputy| deputy.id).collect();
    let missing: Vec<_> = published.deputies.difference(&deputies).collect();
    if !missing.is_empty() {
        return Err(RegistryError::Rejected(format!("{MISSING}{missing:?}")));
    }

    Ok(())
}

/// Who wasn't listed when an import was rejected. Unknown when it was rejected before looking.
pub fn missing_in(reason: &str) -> Option<Vec<i32>> {
    if let Some((_, ids)) = reason.split_once(MISSING) {
        return serde_json::from_str(ids).ok();
    }

    reason.contains(SEATS).then(Vec::new)
}

/// Rejects an unusual number of deputies in a settled month. The Chamber may still be recording the
/// others, above all when a legislature starts, so those only raise an alert.
fn check_seats(exercises: &Exercises, today: Date) -> Result<Option<Alert>, RegistryError> {
    let unusual: Vec<_> = seats_held(exercises, today)
        .filter(|(_, seats)| !(MIN_SEATS_HELD..=MAX_SEATS_HELD).contains(seats))
        .collect();
    let settled = unusual
        .iter()
        .find(|(date, _)| period::is_settled(date.year, date.month, today));
    if let Some((date, seats)) = settled {
        return Err(RegistryError::Rejected(format!(
            "{seats} {SEATS} {date}, outside {MIN_SEATS_HELD} to {MAX_SEATS_HELD}"
        )));
    }

    let mut stretches: Vec<(Date, Date)> = Vec::new();
    for (date, _) in &unusual {
        match stretches.last_mut() {
            Some((_, last)) if last.next() == *date => *last = *date,
            _ => stretches.push((*date, *date)),
        }
    }
    let seats = || unusual.iter().map(|(_, seats)| *seats);

    Ok(seats()
        .min()
        .zip(seats().max())
        .map(|(fewest, most)| Alert::UnusualSeats {
            days: stretches
                .iter()
                .map(|(first, last)| (first.to_string(), last.to_string()))
                .collect(),
            fewest,
            most,
        }))
}

/// How many deputies held a seat at the end of each day until today.
pub fn seats_held(exercises: &Exercises, today: Date) -> impl Iterator<Item = (Date, usize)> {
    std::iter::successors(Some(legislature_days(FIRST_LEGISLATURE).0), |date| Some(date.next()))
        .take_while(move |date| *date <= today)
        .map(|date| {
            let legislature = period::legislature(date.year, date.month);
            let seats = exercises
                .iter()
                .filter(|((_, of), exercise)| *of == legislature && exercise::holds_seat(&exercise.terms, date))
                .count();

            (date, seats)
        })
}

/// The deputies whose days in office changed in a month that was already settled.
fn changed_deputies(exercises: &Exercises, published: &Published) -> Vec<i32> {
    let Some(settled_until) = published.settled_until else {
        return Vec::new();
    };
    let first = legislature_days(FIRST_LEGISLATURE).0;
    let mut days = ExerciseDays::new();
    for ((deputy_id, of), exercise) in exercises {
        for (year, month) in period::months((first.year, first.month), settled_until) {
            let count = exercise::exercise_days(&exercise.terms, year, month);
            if *of == period::legislature(year, month) && count > 0 {
                days.insert((*deputy_id, year, month), count);
            }
        }
    }

    let before: BTreeSet<_> = published.settled_days.iter().collect();
    let after: BTreeSet<_> = days.iter().collect();
    let changed: BTreeSet<i32> = before.symmetric_difference(&after).map(|((id, _, _), _)| *id).collect();

    changed.into_iter().collect()
}
