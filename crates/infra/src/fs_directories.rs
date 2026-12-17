use std::path::{Path, PathBuf};

use domain::ports::Directories;
use domain::{DomainError, Result};

const MAX_CANDIDATES: usize = 50;

/// The local file system, with `~` expansion.
pub struct FsDirectories {
    home: Option<PathBuf>,
}

impl FsDirectories {
    pub fn new() -> Self {
        Self {
            home: etcetera::home_dir().ok(),
        }
    }

    fn expand(&self, raw: &str) -> PathBuf {
        match (raw.strip_prefix('~'), &self.home) {
            (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
                home.join(rest.trim_start_matches('/'))
            }
            _ => PathBuf::from(raw),
        }
    }
}

impl Default for FsDirectories {
    fn default() -> Self {
        Self::new()
    }
}

impl Directories for FsDirectories {
    fn canonical_dir(&self, path: &Path) -> Result<PathBuf> {
        let expanded = self.expand(&path.to_string_lossy());
        let canonical = expanded
            .canonicalize()
            .map_err(|_| DomainError::NotADirectory(expanded.clone()))?;
        if canonical.is_dir() {
            Ok(canonical)
        } else {
            Err(DomainError::NotADirectory(canonical))
        }
    }

    fn complete(&self, partial: &str) -> Vec<String> {
        let (dir_part, prefix) = match partial.rfind('/') {
            Some(index) => partial.split_at(index + 1),
            None => ("", partial),
        };
        let search_dir = if dir_part.is_empty() {
            PathBuf::from(".")
        } else {
            self.expand(dir_part)
        };
        let Ok(entries) = std::fs::read_dir(&search_dir) else {
            return Vec::new();
        };
        let show_hidden = prefix.starts_with('.');
        let mut candidates: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(prefix) && (show_hidden || !name.starts_with('.')))
            .map(|name| format!("{dir_part}{name}/"))
            .collect();
        candidates.sort();
        candidates.truncate(MAX_CANDIDATES);
        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, FsDirectories) {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["alpha", "alps", "beta", ".hidden"] {
            std::fs::create_dir(dir.path().join(sub)).unwrap();
        }
        std::fs::write(dir.path().join("alfile"), "").unwrap();
        let fs = FsDirectories {
            home: Some(dir.path().to_path_buf()),
        };
        (dir, fs)
    }

    #[test]
    fn complete_keeps_tilde_form_and_lists_only_matching_dirs() {
        let (_dir, fs) = fixture();
        assert_eq!(fs.complete("~/al"), ["~/alpha/", "~/alps/"]);
    }

    #[test]
    fn complete_shows_hidden_dirs_only_for_dot_prefix() {
        let (_dir, fs) = fixture();
        assert!(!fs.complete("~/").iter().any(|c| c.contains(".hidden")));
        assert_eq!(fs.complete("~/.h"), ["~/.hidden/"]);
    }

    #[test]
    fn canonical_dir_expands_tilde_and_rejects_files() {
        let (dir, fs) = fixture();
        let expected = dir.path().join("beta").canonicalize().unwrap();
        assert_eq!(fs.canonical_dir(Path::new("~/beta")).unwrap(), expected);
        assert!(matches!(
            fs.canonical_dir(Path::new("~/alfile")),
            Err(DomainError::NotADirectory(_))
        ));
    }

    #[test]
    fn tilde_followed_by_a_name_is_not_the_home_directory() {
        let (_dir, fs) = fixture();
        assert_eq!(fs.expand("~alpha"), PathBuf::from("~alpha"));
        assert_eq!(fs.expand("~"), fs.home.clone().unwrap());
    }
}
