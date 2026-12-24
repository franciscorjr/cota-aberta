use laravel::queue::{Attempt, Queueable, job};

use crate::services::ingestion::pipeline::{JOB_TIMEOUT_SECONDS, RETRY_AFTER_SECONDS};
use crate::services::ingestion::runs::RunNotActive;
use crate::services::registry::errors::RegistryError;
use crate::services::registry::{importer, parts};

/// Lists the deputies, and queues the jobs that collect their histories right after itself.
#[derive(Queueable)]
pub struct ListDeputies {
    pub run_id: i64,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl ListDeputies {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let run_id = self.run_id;
        let parts = match parts::store_list(run_id).await {
            Ok(parts) => parts,
            Err(error) => return retry_or_fail(attempt, error),
        };
        // The queue only adds them if this attempt succeeds, so a retry can't repeat them...
        attempt.prepend_to_chain(parts.into_iter().map(|part| CollectHistories { run_id, part }));

        Ok(())
    }
}

/// Collects the histories of a part of the deputies.
#[derive(Queueable)]
pub struct CollectHistories {
    pub run_id: i64,
    pub part: i32,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl CollectHistories {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        parts::store_histories(self.run_id, self.part)
            .await
            .or_else(|error| retry_or_fail(attempt, error))
    }
}

/// Collects the roles that may add to the quota.
#[derive(Queueable)]
pub struct CollectRoles {
    pub run_id: i64,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl CollectRoles {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        parts::store_roles(self.run_id)
            .await
            .or_else(|error| retry_or_fail(attempt, error))
    }
}

/// Joins the parts into a registry that a version can use.
#[derive(Queueable)]
pub struct CloseRegistry {
    pub run_id: i64,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl CloseRegistry {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        importer::close(self.run_id)
            .await
            .or_else(|error| retry_or_fail(attempt, error))
    }
}

/// Fails at once when another attempt would end in the same way.
fn retry_or_fail(attempt: &Attempt, error: laravel::Error) -> laravel::Result<()> {
    let is_permanent = error.is::<RunNotActive>()
        || error
            .downcast_ref::<RegistryError>()
            .is_some_and(|error| !error.is_transient());
    if !is_permanent {
        return Err(error);
    }
    attempt.fail(error);

    Ok(())
}
