use laravel::db::{self, values};
use laravel::storage;
use sha2::{Digest, Sha256};

use super::content::{Registry, civil_date};
use super::errors::RegistryError;
use super::{missing, parts, validation};
use crate::services::ingestion::limits::limit_statements;
use crate::services::ingestion::runs::{self, RunNotActive, RunStatus};
use crate::support::{gzip, hex};

const BLOCK_ROWS: usize = 1_000;

/// Joins what a run collected and stores it, or reuses the import that already holds it.
pub async fn close(run_id: i64) -> laravel::Result<()> {
    let run = runs::find(run_id).await?;
    if run.status != RunStatus::Running {
        return Err(RunNotActive(run_id).into());
    }
    // The queue may repeat a job that already ended...
    if run.registry_import_id.is_some() {
        return Ok(());
    }

    let (mut registry, mut alerts) = parts::assemble(&run).await?;
    let returned = missing::keep(&mut registry).await?;
    let content = serde_json::to_vec(&registry)?;
    let sha256 = hex(&Sha256::digest(&content));
    let path = archive_path(&sha256);
    archive(&path, &content).await?;

    // A stored registry is checked again too, because the version on the air may have changed...
    match validation::check(&registry, run.date(), validation::published().await?.as_ref()) {
        Ok(found) => alerts.extend(found),
        Err(error) => {
            if let RegistryError::Rejected(reason) = &error {
                record_rejection(run_id, &registry, &sha256, &path, reason).await?;
            }
            return Err(error.into());
        }
    }

    let reused = db::transaction(async |_| {
        limit_statements().await?;
        runs::lock_active(run_id).await?;
        let ready: Option<i64> =
            db::query!("SELECT id FROM registry_imports WHERE sha256 = {sha256} AND status = 'ready' FOR SHARE")
                .select_one_as()
                .await?;
        let import_id = match ready {
            Some(import_id) => import_id,
            None => store(&registry, &sha256, &path).await?,
        };
        db::query!("UPDATE ingestion_runs SET registry_import_id = {import_id} WHERE id = {run_id}")
            .update()
            .await?;
        for deputy_id in &returned {
            missing::welcome_back(*deputy_id).await?;
        }
        for alert in &alerts {
            tracing::warn!(run_id, ?alert, "The registry needs attention");
            runs::alert(run_id, alert).await?;
        }

        Ok(ready.is_some())
    })
    .await?;

    tracing::info!(
        run_id,
        sha256,
        reused,
        deputies = registry.deputies.len(),
        events = registry.event_count(),
        roles = registry.role_count(),
        "Registry imported"
    );

    Ok(())
}

pub fn archive_path(sha256: &str) -> String {
    format!("chamber/registry/{sha256}.json.gz")
}

/// Keeps the content as proof of the source. Its name is its content, so it is written only once.
async fn archive(path: &str, content: &[u8]) -> Result<(), RegistryError> {
    let store = async {
        if !storage::exists(path).await? {
            storage::put(path, gzip(content)?).await?;
        }
        Ok::<_, laravel::Error>(())
    };

    store.await.map_err(|error| RegistryError::Archive(error.to_string()))
}

async fn record_rejection(
    run_id: i64,
    registry: &Registry,
    sha256: &str,
    path: &str,
    reason: &str,
) -> laravel::Result<()> {
    let (deputy_count, event_count) = (registry.deputies.len() as i32, registry.event_count() as i32);
    let collected_at = laravel::now().timestamp();

    db::transaction(async |_| {
        runs::lock_active(run_id).await?;
        db::query!(
            "INSERT INTO registry_imports
                 (sha256, deputy_count, event_count, archive_path, status, reason, collected_at)
             VALUES ({sha256}, {deputy_count}, {event_count}, {path}, 'rejected', {reason}, {collected_at})"
        )
        .insert()
        .await?;

        Ok(())
    })
    .await
}

async fn store(registry: &Registry, sha256: &str, path: &str) -> laravel::Result<i64> {
    let (deputy_count, event_count) = (registry.deputies.len() as i32, registry.event_count() as i32);
    let collected_at = laravel::now().timestamp();
    let import_id: i64 = db::query!(
        "INSERT INTO registry_imports (sha256, deputy_count, event_count, archive_path, status, collected_at)
         VALUES ({sha256}, {deputy_count}, {event_count}, {path}, 'ready', {collected_at}) RETURNING id"
    )
    .insert_returning_id()
    .await?
    .ok_or_else(|| laravel::Error::msg("the registry import has no ID"))?;

    let (mut deputies, mut events, mut terms, mut parties, mut roles) = (vec![], vec![], vec![], vec![], vec![]);
    for deputy in &registry.deputies {
        let deputy_id = deputy.id;
        deputies.push(values! {
            registry_import_id: import_id,
            deputy_id: deputy_id,
            name: deputy.name().unwrap_or_default(),
            photo_url: deputy.photo_url(),
            last_listed_on: deputy.last_listed_on,
        });
        for (position, event) in (1_i32..).zip(&deputy.events) {
            events.push(values! {
                registry_import_id: import_id,
                deputy_id: deputy_id,
                position: position,
                occurred_at: event.occurred_at,
                situation: event.situation.as_deref(),
                condition: event.condition.as_deref(),
                description: event.description.as_deref(),
                party: event.party.as_str(),
                state: event.state.as_deref().unwrap_or_default(),
                legislature: event.legislature,
            });
        }
        for legislature in deputy.legislatures() {
            let state = deputy
                .states(legislature)
                .into_iter()
                .flatten()
                .next()
                .unwrap_or_default();
            for (position, term) in (1_i32..).zip(deputy.exercise(legislature)?.terms) {
                terms.push(values! {
                    registry_import_id: import_id,
                    deputy_id: deputy_id,
                    legislature: legislature,
                    position: position,
                    state: state,
                    first_day: civil_date(term.first_day),
                    last_day: term.last_day.map(civil_date),
                });
            }
        }
        for (position, period) in (1_i32..).zip(&deputy.roles) {
            roles.push(values! {
                registry_import_id: import_id,
                deputy_id: deputy_id,
                position: position,
                role: period.role.as_str(),
                body_type: period.body_type.as_str(),
                body: period.body.as_str(),
                first_day: period.first_day,
                last_day: period.last_day,
            });
        }
        for period in deputy.parties() {
            parties.push(values! {
                registry_import_id: import_id,
                deputy_id: deputy_id,
                party: period.party,
                first_day: civil_date(period.first_day),
                last_day: period.last_day.map(civil_date),
            });
        }
    }

    for (table, mut rows) in [
        ("deputies", deputies),
        ("deputy_events", events),
        ("deputy_terms", terms),
        ("deputy_parties", parties),
        ("deputy_roles", roles),
    ] {
        while !rows.is_empty() {
            let rest = rows.split_off(rows.len().min(BLOCK_ROWS));
            db::table(table).insert(rows).await?;
            rows = rest;
        }
    }

    Ok(import_id)
}
