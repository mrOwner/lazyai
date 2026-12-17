use std::path::Path;

use app::config::Config;
use domain::{DomainError, Result};

/// Reads the user's config file; a missing file means all defaults.
pub fn load_config(path: &Path) -> Result<Config> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(err) => return Err(DomainError::io(format!("reading {}", path.display()), err)),
    };
    toml::from_str(&text).map_err(|err| DomainError::External(format!("{}: {err}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_yields_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load_config(&dir.path().join("none.toml")).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn parse_error_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[sessions]\nunknown_key = 1\n").unwrap();

        let err = load_config(&path).unwrap_err().to_string();

        assert!(err.contains("config.toml"), "{err}");
        assert!(err.contains("unknown_key"), "{err}");
    }

    #[test]
    fn reads_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[sessions]\nremote_control_on_create = true\n").unwrap();

        assert!(
            load_config(&path)
                .unwrap()
                .sessions
                .remote_control_on_create
        );
    }

    #[test]
    fn unreadable_config_is_an_error_not_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_config(dir.path()).is_err());
    }
}
