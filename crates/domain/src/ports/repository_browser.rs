use std::path::Path;

use crate::Result;

/// Opens the forge (GitHub, GitLab) pages of a local git checkout.
pub trait RepositoryBrowser: Send + Sync {
    fn open_repository(&self, project_path: &Path) -> Result<()>;
    fn open_merge_request(&self, project_path: &Path) -> Result<()>;
}
