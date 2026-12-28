//! Deputies the Chamber stopped listing. After a person checks each case, what is already known about
//! them stays in the registry, until they are listed again.

use std::collections::BTreeSet;

use cota_core::exercise;
use cota_core::period::{self, legislature, legislature_days};
use laravel::db;
use laravel::time::Timestamp;
use laravel::time::civil::{self, DateTime};

use super::content::{Deputy, Event, ListedDeputy, Registry, RolePeriod, date};
use super::validation::missing_in;
use crate::services::ingestion::runs::RunStatus;
use crate::services::site::version::day_in_brasilia;

#[derive(Debug, thiserror::Error)]
pub enum MissingError {
    #[error("the last import wasn't rejected because deputy {0} is missing")]
    NotTheCause(i32),
    #[error("deputy {0} was already accepted: import again")]
    AlreadyAccepted(i32),
}

/// Someone a person already checked.
#[derive(Debug, db::FromRow)]
pub struct Accepted {
    pub deputy_id: i32,
    pub last_listed_on: civil::Date,
    pub reason: String,
    pub accepted_at: Timestamp,
}

/// What has to be checked before accepting that someone is gone.
#[derive(Debug)]
pub struct Missing {
    pub deputy_id: i32,
    pub name: String,
    pub last_listed_on: civil::Date,
    /// Until that day.
    pub exercise_days: i64,
    pub used_cents: i64,
    /// The part of it in months after that day, which nobody is compared by.
    pub later_cents: i64,
}

/// Everyone accepted who wasn't listed again.
pub async fn accepted() -> laravel::Result<Vec<Accepted>> {
    db::query!(
        "SELECT deputy_id, last_listed_on, reason, accepted_at FROM missing_deputies
         WHERE returned_at IS NULL ORDER BY deputy_id"
    )
    .select_as()
    .await
}

/// Finds a deputy whose absence rejected the last import. Anyone else can't be accepted.
pub async fn find(deputy_id: i32) -> laravel::Result<Missing> {
    let last: Option<(RunStatus, Option<String>)> =
        db::query!("SELECT status, reason FROM ingestion_runs WHERE NOT is_rebuild ORDER BY id DESC LIMIT 1")
            .select_one_as()
            .await?;
    let is_cause = last.is_some_and(|(status, reason)| {
        status == RunStatus::Rejected
            && reason
                .and_then(|reason| missing_in(&reason))
                .is_some_and(|ids| ids.contains(&deputy_id))
    });
    if !is_cause {
        return Err(MissingError::NotTheCause(deputy_id).into());
    }
    if accepted().await?.iter().any(|accepted| accepted.deputy_id == deputy_id) {
        return Err(MissingError::AlreadyAccepted(deputy_id).into());
    }

    let last_listed_on = last_listed_on(deputy_id).await?;
    let deputy = known(deputy_id, last_listed_on)
        .await?
        .ok_or(MissingError::NotTheCause(deputy_id))?;
    let mut exercise_days = 0;
    for number in deputy.legislatures() {
        let first = legislature_days(number).0;
        let last = date(last_listed_on);
        let terms = deputy.exercise(number)?.terms;
        exercise_days += period::months((first.year, first.month), (last.year, last.month))
            .filter(|(year, month)| legislature(*year, *month) == number)
            .map(|(year, month)| i64::from(exercise::exercise_days(&terms, year, month)))
            .sum::<i64>();
    }
    let (used_cents, later_cents): (i64, i64) = db::query!(
        "SELECT coalesce(sum(used_cents), 0)::bigint,
                coalesce(sum(used_cents) FILTER (WHERE make_date(year, month, 1) > {last_listed_on}), 0)::bigint
         FROM deputy_months
         WHERE snapshot_id = (SELECT snapshot_id FROM current_snapshot) AND deputy_id = {deputy_id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();

    Ok(Missing {
        deputy_id,
        name: deputy.name().unwrap_or_default().into(),
        last_listed_on,
        exercise_days,
        used_cents,
        later_cents,
    })
}

/// Records that a person checked the case. The next import publishes with what is already known.
pub async fn accept(missing: &Missing, reason: &str) -> laravel::Result<()> {
    let accepted_at = laravel::now().timestamp();
    db::query!(
        "INSERT INTO missing_deputies (deputy_id, last_listed_on, reason, accepted_at)
         VALUES ({missing.deputy_id}, {missing.last_listed_on}, {reason}, {accepted_at})"
    )
    .insert()
    .await?;

    Ok(())
}

/// Adds everyone accepted to a registry without them, and returns the ones the Chamber lists again.
pub async fn keep(registry: &mut Registry) -> laravel::Result<Vec<i32>> {
    let listed: BTreeSet<i32> = registry.deputies.iter().map(|deputy| deputy.id).collect();
    let mut returned = Vec::new();
    for accepted in accepted().await? {
        if listed.contains(&accepted.deputy_id) {
            returned.push(accepted.deputy_id);
        } else {
            registry
                .deputies
                .extend(known(accepted.deputy_id, accepted.last_listed_on).await?);
        }
    }
    registry.deputies.sort_by_key(|deputy| deputy.id);

    Ok(returned)
}

pub async fn welcome_back(deputy_id: i32) -> laravel::Result<()> {
    let returned_at = laravel::now().timestamp();
    db::query!(
        "UPDATE missing_deputies SET returned_at = {returned_at}
         WHERE deputy_id = {deputy_id} AND returned_at IS NULL"
    )
    .update()
    .await?;

    Ok(())
}

/// The day of the last check in which the Chamber listed a deputy of the version on the air.
async fn last_listed_on(deputy_id: i32) -> laravel::Result<civil::Date> {
    let stored: Option<(i64, Timestamp)> = db::query!(
        "SELECT runs.id, runs.started_at FROM ingestion_runs runs
         JOIN deputies ON deputies.registry_import_id = runs.registry_import_id
         WHERE deputy_id = {deputy_id} AND last_listed_on IS NULL
         ORDER BY runs.id DESC LIMIT 1"
    )
    .select_one_as()
    .await?;
    let (run_id, listed_at) = stored.ok_or(MissingError::NotTheCause(deputy_id))?;
    // A rejected registry isn't stored, but its reason names everyone it didn't have...
    let rejected: Vec<(Timestamp, Option<String>)> = db::query!(
        "SELECT started_at, reason FROM ingestion_runs
         WHERE id > {run_id} AND status = 'rejected' ORDER BY id DESC"
    )
    .select_as()
    .await?;
    let listed_at = rejected
        .into_iter()
        .find(|(_, reason)| {
            reason
                .as_deref()
                .and_then(missing_in)
                .is_some_and(|ids| !ids.contains(&deputy_id))
        })
        .map_or(listed_at, |(started_at, _)| started_at);

    Ok(day_in_brasilia(listed_at))
}

/// Everything the version on the air knows about a deputy, as the Chamber last published it.
async fn known(deputy_id: i32, last_listed_on: civil::Date) -> laravel::Result<Option<Deputy>> {
    #[derive(db::FromRow)]
    struct Row {
        legislature: i32,
        occurred_at: DateTime,
        situation: Option<String>,
        condition: Option<String>,
        description: Option<String>,
        party: String,
        state: String,
    }

    let deputy: Option<(i64, String, Option<String>)> = db::query!(
        "SELECT registry_import_id, name, photo_url FROM deputies
         WHERE deputy_id = {deputy_id} AND registry_import_id =
               (SELECT registry_import_id FROM snapshots WHERE id = (SELECT snapshot_id FROM current_snapshot))"
    )
    .select_one_as()
    .await?;
    let Some((registry_import_id, name, photo_url)) = deputy else {
        return Ok(None);
    };
    let events: Vec<Row> = db::query!(
        "SELECT legislature, occurred_at, situation, condition, description, party, state FROM deputy_events
         WHERE registry_import_id = {registry_import_id} AND deputy_id = {deputy_id} ORDER BY position"
    )
    .select_as()
    .await?;
    let roles: Vec<(civil::Date, Option<civil::Date>, String, String, String)> = db::query!(
        "SELECT first_day, last_day, role, body_type, body FROM deputy_roles
         WHERE registry_import_id = {registry_import_id} AND deputy_id = {deputy_id} ORDER BY position"
    )
    .select_as()
    .await?;

    let day = date(last_listed_on);
    let mut listed: Vec<_> = events
        .iter()
        .map(|event| (event.legislature, Some(event.state.clone())))
        .collect();
    listed.dedup_by_key(|(legislature, _)| *legislature);
    // Who never had an event only has a name, so nothing says the state...
    if listed.is_empty() {
        listed.push((legislature(day.year, day.month), None));
    }

    Ok(Some(Deputy {
        id: deputy_id,
        listed: listed
            .into_iter()
            .map(|(legislature, state)| ListedDeputy {
                id: deputy_id,
                legislature,
                name: Some(name.clone()),
                state,
                photo_url: photo_url.clone(),
            })
            .collect(),
        events: events
            .into_iter()
            .map(|event| Event {
                legislature: event.legislature,
                occurred_at: event.occurred_at,
                situation: event.situation,
                condition: event.condition,
                description: event.description,
                name: Some(name.clone()),
                party: event.party,
                state: Some(event.state),
            })
            .collect(),
        roles: roles
            .into_iter()
            .map(|(first_day, last_day, role, body_type, body)| RolePeriod {
                first_day,
                last_day,
                role,
                body_type,
                body,
            })
            .collect(),
        last_listed_on: Some(last_listed_on),
    }))
}
