use std::path::{Path, PathBuf};

const MAX_NAME_LEN: usize = 200;

/// Claude's directory name for a project: every character that is not an
/// ASCII letter or digit becomes `-`.
pub fn encode_project_path(path: &Path) -> String {
    path.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The transcript directory of a project. Names longer than 200 characters
/// carry a hash suffix Claude computes itself, so those are found by prefix.
pub fn project_dir(root: &Path, project_path: &Path) -> Option<PathBuf> {
    let encoded = encode_project_path(project_path);
    if encoded.len() <= MAX_NAME_LEN {
        return Some(root.join(encoded));
    }
    let prefix = &encoded[..MAX_NAME_LEN];
    std::fs::read_dir(root)
        .ok()?
        .filter_map(|entry| entry.ok())
        .find(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        .map(|entry| entry.path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_every_non_alphanumeric_char() {
        assert_eq!(
            encode_project_path(Path::new("/Users/me/.claude/my_proj.v2")),
            "-Users-me--claude-my-proj-v2"
        );
    }

    #[test]
    fn short_paths_map_directly_and_long_ones_are_found_by_prefix() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            project_dir(root.path(), Path::new("/a/b")),
            Some(root.path().join("-a-b"))
        );

        let long = format!("/{}", "x".repeat(250));
        let stored = format!(
            "{}-1a2b3c",
            &encode_project_path(Path::new(&long))[..MAX_NAME_LEN]
        );
        std::fs::create_dir(root.path().join(&stored)).unwrap();

        assert_eq!(
            project_dir(root.path(), Path::new(&long)),
            Some(root.path().join(stored))
        );
    }
}
