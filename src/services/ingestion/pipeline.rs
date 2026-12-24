use laravel::config::app::App;
use laravel::queue::{self, JobTimedOut, Queueable, callback};
use laravel::{db, storage};

use super::errors::{ImportError, Rule};
use super::limits::is_cancelled;
use super::runs::{self, AcceptedVariation, RunNotActive, RunStatus};
use super::snapshots::{self, NothingToRebuild, RegistryNotImported, YearNotImported, expected_years};
use crate::jobs::import_year::ImportYear;
use crate::jobs::publish_snapshot::PublishSnapshot;
use crate::jobs::registry::{CloseRegistry, CollectRoles, ListDeputies};
use crate::services::calculation::NoBaseQuota;
use crate::services::registry::errors::RegistryError;

// Every job of the chain follows these limits. With the longest waits, a run must end before it
// is considered stale. The `tries` of the jobs must be literals, so they repeat `JOB_TRIES`...
pub const JOB_TRIES: u32 = 2;
pub const JOB_TIMEOUT_SECONDS: i64 = 85;
pub const RETRY_AFTER_SECONDS: i64 = 60;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("another ingestion run is active")]
    AlreadyRunning,
    #[error("the default disk is local, so the original files would be lost: attach a private bucket")]
    LocalDisk,
    #[error("the last rejected file of {0} doesn't exist or wasn't rejected for its variation")]
    NoVariationToAccept(i32),
}

#[derive(db::FromRow)]
struct RejectedFile {
    csv_sha256: Option<String>,
    rejected_rule: Rule,
}

/// Accepts the drop or variation of the last file rejected for a year. No other file is covered.
pub async fn accept_variation(year: i32, reason: String) -> laravel::Result<AcceptedVariation> {
    let rejected: Option<RejectedFile> = db::query!(
        "SELECT csv_sha256, rejected_rule FROM imports
         WHERE year = {year} AND status = 'rejected' ORDER BY id DESC LIMIT 1"
    )
    .select_one_as()
    .await?;

    match rejected {
        Some(RejectedFile {
            csv_sha256: Some(csv_sha256),
            rejected_rule,
        }) if rejected_rule.is_variation() => Ok(AcceptedVariation {
            year,
            reason,
            csv_sha256,
        }),
        _ => Err(StartError::NoVariationToAccept(year).into()),
    }
}

/// Starts a run: one job per year, the registry, and then the publication. The list of deputies adds
/// the jobs that collect their histories before the roles, and then the registry is closed.
pub async fn start(accepted: Option<AcceptedVariation>) -> laravel::Result<i64> {
    if laravel::config().section::<App>().env.is_production() && storage::path("")?.is_some() {
        return Err(StartError::LocalDisk.into());
    }

    let run_id = runs::start(accepted).await?.ok_or(StartError::AlreadyRunning)?;
    let years = expected_years(runs::find(run_id).await?.date());
    let chain = queue::chain(years.map(|year| ImportYear { run_id, year }))
        .then(ListDeputies { run_id })
        .then(CollectRoles { run_id })
        .then(CloseRegistry { run_id })
        .then(PublishSnapshot { run_id })
        .catch(EndRun { run_id });
    if let Err(error) = chain.await {
        runs::finish(run_id, RunStatus::Failed, Some("the jobs could not be queued")).await?;
        return Err(error);
    }

    Ok(run_id)
}

/// Calculates the version on the air again, without downloading anything. Returns the run, or `None`
/// when its rules are already the current ones.
pub async fn rebuild() -> laravel::Result<Option<i64>> {
    if !snapshots::is_outdated().await? {
        return Ok(None);
    }

    let run_id = runs::start_rebuild().await?.ok_or(StartError::AlreadyRunning)?;
    if let Err(error) = snapshots::rebuild(run_id).await {
        runs::finish(run_id, RunStatus::Failed, Some(&reason(&error))).await?;
        return Err(error);
    }

    Ok(Some(run_id))
}

/// Why a run ended. Only these messages are known to carry nothing from the files.
pub fn reason(error: &laravel::Error) -> String {
    if error.is::<ImportError>()
        || error.is::<RegistryError>()
        || error.is::<YearNotImported>()
        || error.is::<RegistryNotImported>()
        || error.is::<NothingToRebuild>()
        || error.is::<NoBaseQuota>()
        || error.is::<RunNotActive>()
        || error.is::<StartError>()
        || error.is::<JobTimedOut>()
    {
        error.to_string()
    } else if is_cancelled(error) {
        "the database cancelled a statement that took too long".into()
    } else {
        "unexpected error".into()
    }
}

/// How long a run can take when every job uses all its attempts.
pub fn worst_case_seconds(years: usize, registry_parts: usize) -> i64 {
    const LIST_ROLES_CLOSE_AND_PUBLISH: usize = 4;

    let tries = i64::from(JOB_TRIES);
    let job = tries * JOB_TIMEOUT_SECONDS + (tries - 1) * RETRY_AFTER_SECONDS;

    job * (years + registry_parts + LIST_ROLES_CLOSE_AND_PUBLISH) as i64
}

/// Ends a run whose chain stopped. The version on the air isn't touched.
#[derive(Queueable)]
pub struct EndRun {
    pub run_id: i64,
}

#[callback]
impl EndRun {
    async fn catch(self, error: &laravel::Error) -> laravel::Result<()> {
        let status = match error.downcast_ref() {
            Some(ImportError::Rejected { .. }) => RunStatus::Rejected,
            _ if matches!(error.downcast_ref(), Some(RegistryError::Rejected(_))) => RunStatus::Rejected,
            _ => RunStatus::Failed,
        };
        runs::finish(self.run_id, status, Some(&reason(error))).await?;

        Ok(())
    }
}
