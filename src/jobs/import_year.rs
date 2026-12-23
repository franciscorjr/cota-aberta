use laravel::queue::{Attempt, Queueable, job};

use crate::services::ingestion::errors::ImportError;
use crate::services::ingestion::importer;
use crate::services::ingestion::pipeline::{JOB_TIMEOUT_SECONDS, RETRY_AFTER_SECONDS};

/// Imports the Chamber's expense file for a year.
#[derive(Queueable)]
pub struct ImportYear {
    pub run_id: i64,
    pub year: i32,
}

#[job(tries = 2, backoff = RETRY_AFTER_SECONDS.seconds(), timeout = JOB_TIMEOUT_SECONDS.seconds())]
impl ImportYear {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        match importer::import(self.run_id, self.year).await {
            Err(error) if !error.downcast_ref().is_some_and(ImportError::is_transient) => {
                attempt.fail(error);
                Ok(())
            }
            result => result,
        }
    }
}
