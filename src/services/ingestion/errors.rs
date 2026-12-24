use std::fmt;

use laravel::db::{self, DatabaseError};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::limits::CANCELLED;

/// Why an import didn't finish. No message ever carries a value read from the file.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("{year}: the file was rejected: {rejection}")]
    Rejected { year: i32, rejection: Rejection },
    #[error("{year}: the Chamber answered with status {status}")]
    Status { year: i32, status: u16 },
    #[error("{year}: the connection to the Chamber failed")]
    Connection { year: i32 },
    #[error("{year}: the download took too long")]
    TimedOut { year: i32 },
    #[error("{year}: the ZIP is larger than {limit} bytes")]
    ZipTooLarge { year: i32, limit: usize },
    #[error("{year}: the original file could not be archived: {reason}")]
    Archive { year: i32, reason: String },
    #[error("{year}: the database failed while {action} (code {code})")]
    Database {
        year: i32,
        action: String,
        code: String,
        transient: bool,
    },
}

impl ImportError {
    /// Whether another attempt could succeed: lost connections, timeouts, and statuses 429 and 5xx.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Connection { .. } | Self::TimedOut { .. } | Self::Archive { .. } => true,
            Self::Status { status, .. } => *status == 429 || *status >= 500,
            Self::Database { transient, .. } => *transient,
            Self::Rejected { .. } | Self::ZipTooLarge { .. } => false,
        }
    }

    /// Replaces a database error, whose message can quote a bound value, with its code.
    pub fn database(year: i32, action: impl Into<String>, error: &laravel::Error) -> Self {
        const LOCK_TIMEOUT: &str = "55P03";

        let database = error.downcast_ref::<DatabaseError>();
        let code = database
            .and_then(DatabaseError::as_server_error)
            .and_then(|server| server.code.clone());
        let timed_out = matches!(database, Some(DatabaseError::PoolTimedOut))
            || matches!(code.as_deref(), Some(LOCK_TIMEOUT | CANCELLED));

        Self::Database {
            year,
            action: action.into(),
            code: code.unwrap_or_else(|| "none".into()),
            transient: timed_out || db::is_lost_connection(error),
        }
    }
}

/// A rule that a file broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    UnreadableZip,
    CsvTooLarge,
    Columns,
    UnreadableRow,
    Period,
    Value,
    ZeroDocument,
    SupplierDocument,
    RowCount,
    Empty,
    RowDrop,
    TotalChange,
    TypeDrop,
}

impl Rule {
    /// Whether a person may accept the file after checking it.
    pub fn is_variation(self) -> bool {
        matches!(self, Self::RowDrop | Self::TotalChange | Self::TypeDrop)
    }
}

/// Says where a file broke a rule, but never with which content.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub struct Rejection {
    pub rule: Rule,
    pub detail: String,
}

impl Rejection {
    pub fn new(rule: Rule, detail: impl Into<String>) -> Self {
        Self {
            rule,
            detail: detail.into(),
        }
    }

    pub fn at(rule: Rule, row: i32, column: &str, problem: &str) -> Self {
        Self::new(rule, format!("row {row}, column {column}: {problem}"))
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.detail)
    }
}
