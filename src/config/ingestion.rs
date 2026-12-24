use std::time::Duration;

use laravel::config::Section;

/// Shorter than a job and no longer than the wait for its next attempt, so that no statement of an
/// interrupted job is still running by then.
pub const MAX_STATEMENT_SECONDS: u64 = 60;

#[derive(Clone, Section)]
pub struct Ingestion {
    #[env("INGESTION_STATEMENT_TIMEOUT", seconds, default = 60)]
    statement_timeout: Duration,
}

impl Ingestion {
    /// How long a statement may take. The environment can only lower it.
    pub fn statement_timeout(&self) -> Duration {
        // PostgreSQL takes zero as no limit at all...
        self.statement_timeout
            .clamp(Duration::from_secs(1), Duration::from_secs(MAX_STATEMENT_SECONDS))
    }
}
