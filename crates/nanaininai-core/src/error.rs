use thiserror::Error;

/// Errors returned by core and service operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Invalid input supplied by the user or configuration file.
    #[error("{0}")]
    InvalidInput(String),
    /// The operation is not supported on this platform or environment.
    #[error("{0}")]
    NotSupported(String),
    /// A lower-level operation failed.
    #[error("{0}")]
    Operation(String),
    /// File system error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl CoreError {
    pub fn operation(message: impl Into<String>) -> Self {
        CoreError::Operation(message.into())
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        CoreError::InvalidInput(message.into())
    }
}

pub type CoreResult<T> = Result<T, CoreError>;
