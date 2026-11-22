//! Error types for pacman-contrib.

/// Errors in contrib operations.
#[derive(Debug, thiserror::Error)]
pub enum ContribError {
    /// I/O error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// Package database parse error.
    #[error("db error: {0}")]
    Db(String),

    /// Package not found.
    #[error("package not found: {0}")]
    NotFound(String),
}
