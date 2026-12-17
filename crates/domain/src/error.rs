use std::path::PathBuf;

/// Errors every layer can raise through the ports.
#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("not a directory: {0}")]
    NotADirectory(PathBuf),
    #[error("project already added: {0}")]
    DuplicateProject(PathBuf),
    #[error("unknown provider: {0}")]
    UnknownProvider(String),
    #[error("{0} is not supported by provider {1}")]
    Unsupported(&'static str, String),
    #[error("process {0} is not running")]
    ProcessNotRunning(u64),
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    External(String),
}

impl DomainError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, DomainError>;
