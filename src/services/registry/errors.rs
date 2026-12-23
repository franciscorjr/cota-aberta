use laravel::http::client;

/// Why the registry wasn't imported. No message carries text from the Chamber's answers.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("the registry was rejected: {0}")]
    Rejected(String),
    #[error("the Chamber answered {what} with status {status}")]
    Status { what: String, status: u16 },
    #[error("the connection to the Chamber failed for {what}")]
    Connection { what: String },
    #[error("the Chamber's answer to {what} doesn't have the expected format")]
    Unreadable { what: String },
    #[error("the registry is incomplete: {0}")]
    Incomplete(String),
    #[error("the registry could not be archived: {0}")]
    Archive(String),
}

impl RegistryError {
    /// Whether another attempt could succeed: lost connections, and statuses 429 and 5xx.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Connection { .. } | Self::Archive(_) => true,
            Self::Status { status, .. } => is_transient_status(*status),
            Self::Rejected(_) | Self::Unreadable { .. } | Self::Incomplete(_) => false,
        }
    }

    /// Drops the body of the answer, which the client's own message quotes.
    pub fn request(what: &str, error: &client::Error) -> Self {
        let what = what.to_owned();

        match error {
            client::Error::Connection(_) => Self::Connection { what },
            client::Error::Status(response) => Self::Status {
                what,
                status: response.status().as_u16(),
            },
            _ => Self::Unreadable { what },
        }
    }
}

pub fn is_transient_status(status: u16) -> bool {
    status == 429 || status >= 500
}
