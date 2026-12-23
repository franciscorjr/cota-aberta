use laravel::queue::{Attempt, Queueable, job};

use crate::services::calculation::NoBaseQuota;
use crate::services::ingestion::pipeline::{JOB_TIMEOUT_SECONDS, RETRY_AFTER_SECONDS};
use crate::services::ingestion::runs::RunNotActive;
use crate::services::ingestion::snapshots::{self, RegistryNotImported, YearNotImported};

/// Puts on the air what an ingestion run validated.
#[derive(Queueable)]
pub struct PublishSnapshot {
    pub run_id: i64,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl PublishSnapshot {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        match snapshots::publish(self.run_id).await {
            Err(error)
                if error.is::<YearNotImported>()
                    || error.is::<RegistryNotImported>()
                    || error.is::<NoBaseQuota>()
                    || error.is::<RunNotActive>() =>
            {
                attempt.fail(error);
                Ok(())
            }
            result => result,
        }
    }
}
