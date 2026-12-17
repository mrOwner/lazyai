use std::path::PathBuf;

use domain::{DomainError, Result};
use etcetera::base_strategy::{BaseStrategy, Xdg};

const APP_DIR: &str = "lazyai";
const MAX_SOCKET_PATH: usize = 100;

/// Where lazyai keeps its files. Follows XDG on every OS, macOS included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub state_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<AppPaths> {
        let xdg =
            Xdg::new().map_err(|_| DomainError::External("cannot find home directory".into()))?;
        let data_dir = xdg.data_dir().join(APP_DIR);
        let state_dir = xdg
            .state_dir()
            .map(|dir| dir.join(APP_DIR))
            .unwrap_or_else(|| data_dir.clone());
        Ok(AppPaths {
            config_dir: xdg.config_dir().join(APP_DIR),
            data_dir,
            state_dir,
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn projects_file(&self) -> PathBuf {
        self.data_dir.join("projects.toml")
    }

    pub fn log_dir(&self) -> PathBuf {
        self.state_dir.clone()
    }

    /// Socket a running lazyai instance listens on for provider hooks.
    pub fn hook_socket(&self, pid: u32) -> PathBuf {
        let name = format!("hook-{pid}.sock");
        let preferred = self.state_dir.join(&name);
        if preferred.as_os_str().len() <= MAX_SOCKET_PATH {
            preferred
        } else {
            std::env::temp_dir().join(format!("lazyai-{name}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(state: &str) -> AppPaths {
        AppPaths {
            config_dir: "/c".into(),
            data_dir: "/d".into(),
            state_dir: state.into(),
        }
    }

    #[test]
    fn hook_socket_lives_in_state_dir_when_short() {
        assert_eq!(paths("/s").hook_socket(7), PathBuf::from("/s/hook-7.sock"));
    }

    #[test]
    fn hook_socket_falls_back_to_temp_dir_when_path_is_too_long() {
        let long = format!("/{}", "x".repeat(120));
        let socket = paths(&long).hook_socket(7);
        assert!(socket.starts_with(std::env::temp_dir()));
        assert!(socket.ends_with("lazyai-hook-7.sock"));
    }

    #[test]
    fn files_live_in_their_xdg_directories() {
        let paths = paths("/s");
        assert_eq!(paths.config_file(), PathBuf::from("/c/config.toml"));
        assert_eq!(paths.projects_file(), PathBuf::from("/d/projects.toml"));
        assert_eq!(paths.log_dir(), PathBuf::from("/s"));
    }
}
