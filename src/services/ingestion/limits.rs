use laravel::db::{self, AssertSqlSafe, DatabaseError};

use crate::config::ingestion::Ingestion;

/// PostgreSQL's code for a statement it cancelled.
pub const CANCELLED: &str = "57014";

/// Makes PostgreSQL cancel the slow statements of the current transaction. The worker only stops
/// waiting for a job that takes too long: its statement would go on, with every lock it holds.
pub async fn limit_statements() -> laravel::Result<()> {
    let limit = laravel::config().section::<Ingestion>().statement_timeout().as_millis();
    db::default_connection()?
        .query(AssertSqlSafe(format!("SET LOCAL statement_timeout = {limit}")))
        .statement()
        .await?;

    Ok(())
}

pub fn is_cancelled(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .is_some_and(|server| server.code.as_deref() == Some(CANCELLED))
}
