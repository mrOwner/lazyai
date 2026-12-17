use std::sync::Arc;
use std::time::SystemTime;

use domain::ports::{HookBridge, LaunchMode, LaunchRequest, ProcessHost};
use domain::{
    AgentStatus, DomainError, HookMessage, ProcessId, Project, Result, Session, SessionId, TermSize,
};

use crate::ProviderRegistry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    pub session: Session,
    pub running: bool,
}

struct Running {
    session: Session,
    process: ProcessId,
    current: SessionId,
}

impl Running {
    fn is(&self, session: &Session) -> bool {
        self.session.provider == session.provider && self.current == session.id
    }

    fn listed(&self) -> Session {
        Session {
            id: self.current.clone(),
            ..self.session.clone()
        }
    }
}

/// Stored and running AI sessions of projects.
pub struct SessionService {
    registry: ProviderRegistry,
    host: Arc<dyn ProcessHost>,
    hook_bridge: Option<HookBridge>,
    remote_control_on_create: bool,
    running: Vec<Running>,
}

impl SessionService {
    pub fn new(
        registry: ProviderRegistry,
        host: Arc<dyn ProcessHost>,
        hook_bridge: Option<HookBridge>,
        remote_control_on_create: bool,
    ) -> Self {
        Self {
            registry,
            host,
            hook_bridge,
            remote_control_on_create,
            running: Vec::new(),
        }
    }

    pub fn list(&self, project: &Project) -> Result<Vec<SessionEntry>> {
        let mut entries = Vec::new();
        for provider in self.registry.all() {
            for session in provider.sessions().list(&project.path)? {
                let running = self.process(&session).is_some();
                entries.push(SessionEntry { session, running });
            }
        }
        for running in self
            .running
            .iter()
            .filter(|r| r.session.project_path == project.path)
        {
            if !entries.iter().any(|e| running.is(&e.session)) {
                entries.push(SessionEntry {
                    session: running.listed(),
                    running: true,
                });
            }
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.session.updated_at));
        Ok(entries)
    }

    pub fn create(&mut self, project: &Project, size: TermSize) -> Result<(Session, ProcessId)> {
        let provider = self.registry.default_provider()?;
        let id = provider.launcher().new_session_id();
        let session = Session {
            id: id.clone(),
            provider: provider.id(),
            project_path: project.path.clone(),
            title: "New session".into(),
            updated_at: SystemTime::now(),
        };
        let process = self.spawn(
            &session,
            LaunchMode::New(id),
            self.remote_control_on_create,
            size,
        )?;
        Ok((session, process))
    }

    pub fn open(&mut self, session: &Session, size: TermSize) -> Result<ProcessId> {
        if let Some(process) = self.process(session) {
            return Ok(process);
        }
        self.spawn(session, LaunchMode::Resume(session.id.clone()), false, size)
    }

    pub fn process(&self, session: &Session) -> Option<ProcessId> {
        self.running
            .iter()
            .find(|r| r.is(session))
            .map(|r| r.process)
    }

    /// Id the running process was launched with, which hooks and statuses use,
    /// for a session listed under either that id or the one the provider switched to.
    pub fn origin(&self, session: &Session) -> Option<&SessionId> {
        self.running
            .iter()
            .find(|r| r.is(session))
            .map(|r| &r.session.id)
    }

    /// The provider started a new transcript in the running process launched as `origin`
    /// (for example after `/clear`).
    pub fn follow(&mut self, origin: &SessionId, current: SessionId) {
        if let Some(running) = self.running.iter_mut().find(|r| &r.session.id == origin) {
            running.current = current;
        }
    }

    pub fn session_of(&self, process: ProcessId) -> Option<&Session> {
        self.running
            .iter()
            .find(|r| r.process == process)
            .map(|r| &r.session)
    }

    pub fn running(&self) -> impl Iterator<Item = &Session> {
        self.running.iter().map(|r| &r.session)
    }

    pub fn running_session(&self, id: &SessionId) -> Option<&Session> {
        self.running
            .iter()
            .find(|r| &r.session.id == id)
            .map(|r| &r.session)
    }

    /// Stops the session's process and keeps its transcript, so it can be resumed.
    /// Returns whether a process was running.
    pub fn close(&mut self, session: &Session) -> Result<bool> {
        let Some(process) = self.process(session) else {
            return Ok(false);
        };
        self.host.kill(process)?;
        self.forget(process);
        Ok(true)
    }

    pub fn delete(&mut self, session: &Session) -> Result<()> {
        self.close(session)?;
        self.registry
            .get(&session.provider)?
            .sessions()
            .delete(session)
    }

    /// Typing into a session that is working or asking would answer its prompt,
    /// so remote control is switched only when it waits for a new message.
    pub fn toggle_remote_control(&self, session: &Session, status: AgentStatus) -> Result<()> {
        if matches!(status, AgentStatus::InProgress | AgentStatus::NeedsInput) {
            return Err(DomainError::External(
                "wait until the session finishes its turn, then toggle remote control".into(),
            ));
        }
        let provider = self.registry.get(&session.provider)?;
        let remote = provider
            .remote_control()
            .ok_or_else(|| DomainError::Unsupported("remote control", provider.id().to_string()))?;
        let process = self
            .process(session)
            .ok_or_else(|| DomainError::External("open the session first (enter)".into()))?;
        self.host.write(process, &remote.toggle_input())
    }

    pub fn forget(&mut self, process: ProcessId) -> Option<Session> {
        let index = self.running.iter().position(|r| r.process == process)?;
        Some(self.running.remove(index).session)
    }

    fn spawn(
        &mut self,
        session: &Session,
        mode: LaunchMode,
        remote_control: bool,
        size: TermSize,
    ) -> Result<ProcessId> {
        let provider = self.registry.get(&session.provider)?;
        let request = LaunchRequest {
            project_path: session.project_path.clone(),
            mode,
            remote_control,
            hook_bridge: self.hook_bridge.clone(),
        };
        let spec = provider
            .launcher()
            .command(&request)?
            .env(HookMessage::ORIGIN_ENV, session.id.as_str());
        let process = self.host.spawn(&spec, size)?;
        self.running.push(Running {
            session: session.clone(),
            process,
            current: session.id.clone(),
        });
        Ok(process)
    }
}

#[cfg(test)]
#[path = "session_service_tests.rs"]
mod tests;
