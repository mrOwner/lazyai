use std::path::PathBuf;

/// Directories the user worked in lately, most recent or most frequent first.
/// A source that is unavailable returns nothing.
pub trait RecentDirectories: Send + Sync {
    fn recent(&self) -> Vec<PathBuf>;
}
