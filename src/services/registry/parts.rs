//! Collects the registry in parts, each one small enough for a job.

use std::collections::{BTreeMap, BTreeSet};

use cota_core::period;
use laravel::db;
use laravel::stream::{self, StreamExt, TryStreamExt};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::api;
use super::content::{Event, ListedDeputy, Registry};
use super::errors::RegistryError;
use super::roles::{self, Collected};
use crate::services::ingestion::runs::{self, Alert, Run, RunNotActive, RunStatus};

pub const FIRST_LEGISLATURE: i32 = 57;
pub const DEPUTIES_PER_PART: usize = 150;
pub const CONCURRENT_REQUESTS: usize = 4;
const ROLES: i32 = -1;
const LIST: i32 = 0;

/// Stores the list of deputies and returns the numbers of the parts their histories make. Repeating
/// it uses the stored list, so the parts never change during a run.
pub async fn store_list(run_id: i64) -> laravel::Result<Vec<i32>> {
    let run = active_run(run_id).await?;
    if load::<Vec<ListedDeputy>>(run_id, LIST).await?.is_none() {
        let mut deputies = Vec::new();
        for legislature in FIRST_LEGISLATURE..=last_legislature(&run) {
            let listed = api::deputies(legislature).await?;
            if listed.is_empty() && !may_be_empty(&run, legislature) {
                return Err(
                    RegistryError::Incomplete(format!("the list of legislature {legislature} is empty")).into(),
                );
            }
            deputies.extend(listed);
        }
        store(run_id, LIST, &deputies).await?;
    }

    Ok((1..=chunks(&list(run_id).await?).len() as i32).collect())
}

/// Stores the histories of a part. A deputy without an answer fails the whole part.
pub async fn store_histories(run_id: i64, part: i32) -> laravel::Result<()> {
    active_run(run_id).await?;
    if load::<BTreeMap<i32, Vec<Event>>>(run_id, part).await?.is_some() {
        return Ok(());
    }

    let deputies = chunks(&list(run_id).await?)
        .into_iter()
        .nth(part as usize - 1)
        .ok_or_else(|| RegistryError::Incomplete(format!("part {part} doesn't exist")))?;
    let histories: BTreeMap<i32, Vec<Event>> = stream::iter(deputies)
        .map(async |deputy_id| Ok::<_, RegistryError>((deputy_id, api::history(deputy_id).await?)))
        .buffered(CONCURRENT_REQUESTS)
        .try_collect()
        .await?;

    store(run_id, part, &histories).await
}

/// Stores the roles of every deputy. Repeating it keeps what was stored, so nothing is duplicated.
pub async fn store_roles(run_id: i64) -> laravel::Result<()> {
    let run = active_run(run_id).await?;
    if load::<Collected>(run_id, ROLES).await?.is_some() {
        return Ok(());
    }

    let collected = roles::collect(FIRST_LEGISLATURE..=last_legislature(&run)).await?;

    store(run_id, ROLES, &collected).await
}

/// Joins every part of a run, or fails if one is missing. Also returns what is worth looking at in
/// the roles.
pub async fn assemble(run: &Run) -> laravel::Result<(Registry, Vec<Alert>)> {
    let list = list(run.id).await?;
    let mut histories = BTreeMap::new();
    for part in 1..=chunks(&list).len() as i32 {
        let part: BTreeMap<i32, Vec<Event>> = load(run.id, part)
            .await?
            .ok_or_else(|| RegistryError::Incomplete(format!("part {part} was not collected")))?;
        histories.extend(part);
    }

    let collected: Collected = load(run.id, ROLES)
        .await?
        .ok_or_else(|| RegistryError::Incomplete("the roles were not collected".into()))?;

    let mut registry = Registry::new(list, histories, FIRST_LEGISLATURE, last_legislature(run))?;
    let alerts = collected.assign_to(&mut registry);

    Ok((registry, alerts))
}

pub fn last_legislature(run: &Run) -> i32 {
    let date = run.date();

    period::legislature(date.year, date.month)
}

/// The Chamber may take the first month of a new legislature to list its deputies.
fn may_be_empty(run: &Run, legislature: i32) -> bool {
    let (today, first_day) = (run.date(), period::legislature_days(legislature).0);

    legislature > FIRST_LEGISLATURE && (today.year, today.month) == (first_day.year, first_day.month)
}

async fn active_run(run_id: i64) -> laravel::Result<Run> {
    let run = runs::find(run_id).await?;
    if run.status != RunStatus::Running {
        return Err(RunNotActive(run_id).into());
    }

    Ok(run)
}

async fn list(run_id: i64) -> laravel::Result<Vec<ListedDeputy>> {
    load(run_id, LIST)
        .await?
        .ok_or_else(|| RegistryError::Incomplete("the list of deputies was not collected".into()).into())
}

/// The deputies of each part, in a fixed order and without repetition.
fn chunks(list: &[ListedDeputy]) -> Vec<Vec<i32>> {
    let deputies: BTreeSet<i32> = list.iter().map(|deputy| deputy.id).collect();
    let deputies: Vec<i32> = deputies.into_iter().collect();

    deputies.chunks(DEPUTIES_PER_PART).map(<[i32]>::to_vec).collect()
}

async fn load<T: DeserializeOwned>(run_id: i64, part: i32) -> laravel::Result<Option<T>> {
    let content: Option<String> =
        db::query!("SELECT content FROM registry_parts WHERE run_id = {run_id} AND part = {part}")
            .select_one_as()
            .await?;

    Ok(content.as_deref().map(serde_json::from_str).transpose()?)
}

async fn store(run_id: i64, part: i32, content: &impl Serialize) -> laravel::Result<()> {
    let content = serde_json::to_string(content)?;
    db::query!(
        "INSERT INTO registry_parts (run_id, part, content) VALUES ({run_id}, {part}, {content})
         ON CONFLICT (run_id, part) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}
