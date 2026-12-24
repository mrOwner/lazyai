use std::path::PathBuf;

use domain::ProviderId;
use domain::ports::{
    AiProvider, HookInterpreter, RemoteControl, SessionLauncher, SessionRepository,
};

use super::hooks::ClaudeHooks;
use super::launcher::ClaudeLauncher;
use super::remote_control::ClaudeRemoteControl;
use super::session_store::ClaudeSessionStore;

pub const PROVIDER_ID: &str = "claude";

/// Claude Code, run through its `claude` CLI.
pub struct ClaudeProvider {
    sessions: ClaudeSessionStore,
    launcher: ClaudeLauncher,
    hooks: ClaudeHooks,
    remote_control: ClaudeRemoteControl,
}

impl ClaudeProvider {
    pub fn new(command: String, extra_args: Vec<String>, projects_root: PathBuf) -> Self {
        Self {
            sessions: ClaudeSessionStore::new(projects_root),
            launcher: ClaudeLauncher::new(command, extra_args),
            hooks: ClaudeHooks,
            remote_control: ClaudeRemoteControl,
        }
    }

    /// `$CLAUDE_CONFIG_DIR/projects`, or `~/.claude/projects`.
    pub fn default_projects_root() -> PathBuf {
        let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| etcetera::home_dir().ok().map(|home| home.join(".claude")))
            .unwrap_or_else(|| PathBuf::from(".claude"));
        config_dir.join("projects")
    }
}

impl AiProvider for ClaudeProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new(PROVIDER_ID)
    }

    fn display_name(&self) -> &'static str {
        "Claude Code"
    }

    fn sessions(&self) -> &dyn SessionRepository {
        &self.sessions
    }

    fn launcher(&self) -> &dyn SessionLauncher {
        &self.launcher
    }

    fn hooks(&self) -> Option<&dyn HookInterpreter> {
        Some(&self.hooks)
    }

    fn remote_control(&self) -> Option<&dyn RemoteControl> {
        Some(&self.remote_control)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_claude_with_hooks_and_remote_control() {
        let provider = ClaudeProvider::new("claude".into(), Vec::new(), PathBuf::from("/none"));

        assert_eq!(provider.id(), ProviderId::new("claude"));
        assert_eq!(provider.display_name(), "Claude Code");
        assert!(provider.hooks().is_some());
        assert_eq!(
            provider.remote_control().map(RemoteControl::toggle_input),
            Some(b"/remote-control\r".to_vec())
        );
    }

    #[test]
    fn default_projects_root_is_inside_a_claude_directory() {
        let root = ClaudeProvider::default_projects_root();
        assert!(root.ends_with("projects"));
        assert!(root.parent().is_some_and(|p| p != std::path::Path::new("")));
    }
}
