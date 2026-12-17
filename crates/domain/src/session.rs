use std::path::PathBuf;
use std::time::SystemTime;

use crate::{ProviderId, SessionId};

/// A conversation with an AI provider inside a project directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub provider: ProviderId,
    pub project_path: PathBuf,
    pub title: String,
    pub updated_at: SystemTime,
}
