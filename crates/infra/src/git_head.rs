use std::fs;
use std::path::{Path, PathBuf};

use domain::ports::BranchReader;

const SHORT_COMMIT: usize = 7;

/// Reads the branch from `.git/HEAD` without running git, so it is cheap to poll.
/// Linked worktrees and submodules, where `.git` is a file, are followed.
pub struct GitHeadReader;

impl BranchReader for GitHeadReader {
    fn branch(&self, path: &Path) -> Option<String> {
        let head = fs::read_to_string(git_dir(path)?.join("HEAD")).ok()?;
        let head = head.trim();
        match head.strip_prefix("ref: ") {
            Some(reference) => Some(
                reference
                    .strip_prefix("refs/heads/")
                    .unwrap_or(reference)
                    .to_owned(),
            ),
            None => Some(head.chars().take(SHORT_COMMIT).collect()),
        }
    }
}

fn git_dir(path: &Path) -> Option<PathBuf> {
    let dot_git = path.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let pointer = fs::read_to_string(&dot_git).ok()?;
    let target = pointer.trim().strip_prefix("gitdir:")?.trim();
    Some(path.join(target))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "git {args:?}");
    }

    fn repo(branch: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", branch]);
        git(dir.path(), &["commit", "-q", "--allow-empty", "-m", "init"]);
        dir
    }

    #[test]
    fn reads_the_branch_with_slashes() {
        let repo = repo("feature/login");
        assert_eq!(
            GitHeadReader.branch(repo.path()).as_deref(),
            Some("feature/login")
        );
    }

    #[test]
    fn detached_head_is_a_short_commit() {
        let repo = repo("main");
        git(repo.path(), &["checkout", "-q", "--detach"]);

        let branch = GitHeadReader.branch(repo.path()).unwrap();

        assert_eq!(branch.len(), SHORT_COMMIT);
        assert!(branch.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn linked_worktree_has_its_own_branch() {
        let repo = repo("main");
        let worktree = tempfile::tempdir().unwrap();
        let path = worktree.path().join("wt");
        git(
            repo.path(),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "hotfix",
                path.to_str().unwrap(),
            ],
        );

        assert_eq!(GitHeadReader.branch(&path).as_deref(), Some("hotfix"));
        assert_eq!(GitHeadReader.branch(repo.path()).as_deref(), Some("main"));
    }

    #[test]
    fn plain_directory_has_no_branch() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(GitHeadReader.branch(dir.path()), None);
        std::fs::write(dir.path().join(".git"), "not a pointer").unwrap();
        assert_eq!(GitHeadReader.branch(dir.path()), None);
    }
}
