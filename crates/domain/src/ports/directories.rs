use std::path::{Path, PathBuf};

use crate::Result;

/// Access to the local directory tree, for choosing project folders.
pub trait Directories: Send + Sync {
    fn canonical_dir(&self, path: &Path) -> Result<PathBuf>;
    fn complete(&self, partial: &str) -> Vec<String>;
}
