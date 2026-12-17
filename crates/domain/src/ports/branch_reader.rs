use std::path::Path;

/// The checked-out branch of a working copy.
pub trait BranchReader: Send + Sync {
    /// The branch name, a short commit id when detached, or `None` outside a repository.
    fn branch(&self, path: &Path) -> Option<String>;
}
