use std::path::{Path, PathBuf};

use crate::{AgentStatus, CommandSpec, ProviderId, Result, Session, SessionId};

/// An AI coding assistant lazyai can host. Optional capabilities return `None`
/// when the provider lacks them, so callers never branch on the provider id.
pub trait AiProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn display_name(&self) -> &str;
    fn sessions(&self) -> &dyn SessionRepository;
    fn launcher(&self) -> &dyn SessionLauncher;
    fn hooks(&self) -> Option<&dyn HookInterpreter> {
        None
    }
    fn remote_control(&self) -> Option<&dyn RemoteControl> {
        None
    }
}

/// Stored conversations of a provider.
pub trait SessionRepository: Send + Sync {
    fn list(&self, project_path: &Path) -> Result<Vec<Session>>;
    fn delete(&self, session: &Session) -> Result<()>;
}

/// Builds the command that runs a provider's interactive session.
pub trait SessionLauncher: Send + Sync {
    fn new_session_id(&self) -> SessionId;
    fn command(&self, request: &LaunchRequest) -> Result<CommandSpec>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchMode {
    New(SessionId),
    Resume(SessionId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchRequest {
    pub project_path: PathBuf,
    pub mode: LaunchMode,
    pub remote_control: bool,
    pub hook_bridge: Option<HookBridge>,
}

/// How a provider's hooks reach lazyai: `<program> hook <provider> <event>`
/// with the hook payload on stdin, delivered to `socket`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookBridge {
    pub program: PathBuf,
    pub socket: PathBuf,
}

/// Turns a provider hook call into a status change.
pub trait HookInterpreter: Send + Sync {
    fn interpret(&self, event: &str, payload: &str) -> Option<StatusUpdate>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusUpdate {
    pub session_id: SessionId,
    pub status: AgentStatus,
}

/// Switches remote control of a running session by typing into it.
pub trait RemoteControl: Send + Sync {
    fn toggle_input(&self) -> Vec<u8>;
}
