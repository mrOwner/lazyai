use std::path::PathBuf;

use crate::ProjectId;

/// A directory the user works on with AI sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub path: PathBuf,
}

impl Project {
    pub fn from_path(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        Self {
            id: ProjectId::new(path.display().to_string()),
            name,
            path,
        }
    }
}
