use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::ports::{
    AiProvider, HookInterpreter, LaunchMode, LaunchRequest, RemoteControl, SessionLauncher,
    SessionRepository, StatusUpdate,
};
use crate::{AgentStatus, CommandSpec, ProviderId, Result, Session, SessionId};

/// A provider with stored sessions in memory. Hooks: event `start` → in progress,
/// `stop` → done, `ask` → needs input, `idle` → idle; the payload is the session id.
pub struct FakeProvider {
    id: &'static str,
    remote_control: bool,
    sessions: Mutex<Vec<Session>>,
    launches: Mutex<Vec<LaunchRequest>>,
    deleted: Mutex<Vec<SessionId>>,
    next_id: Mutex<u32>,
}

impl FakeProvider {
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            remote_control: true,
            sessions: Mutex::new(Vec::new()),
            launches: Mutex::new(Vec::new()),
            deleted: Mutex::new(Vec::new()),
            next_id: Mutex::new(0),
        }
    }

    pub fn without_remote_control(mut self) -> Self {
        self.remote_control = false;
        self
    }

    /// Stores a session updated `age_secs` seconds before a fixed point in time.
    pub fn with_session(self, id: &str, project: &Path, title: &str, age_secs: u64) -> Self {
        self.store(Session {
            id: SessionId::new(id),
            provider: ProviderId::new(self.id),
            project_path: project.to_path_buf(),
            title: title.into(),
            updated_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - age_secs),
        });
        self
    }

    pub fn store(&self, session: Session) {
        lock(&self.sessions).push(session);
    }

    pub fn launches(&self) -> Vec<LaunchRequest> {
        lock(&self.launches).clone()
    }

    pub fn deleted(&self) -> Vec<SessionId> {
        lock(&self.deleted).clone()
    }

    pub const TOGGLE: &'static [u8] = b"/toggle-remote\r";
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl AiProvider for FakeProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new(self.id)
    }
    fn display_name(&self) -> &str {
        self.id
    }
    fn sessions(&self) -> &dyn SessionRepository {
        self
    }
    fn launcher(&self) -> &dyn SessionLauncher {
        self
    }
    fn hooks(&self) -> Option<&dyn HookInterpreter> {
        Some(self)
    }
    fn remote_control(&self) -> Option<&dyn RemoteControl> {
        if self.remote_control {
            Some(self)
        } else {
            None
        }
    }
}

impl SessionRepository for FakeProvider {
    fn list(&self, project_path: &Path) -> Result<Vec<Session>> {
        Ok(lock(&self.sessions)
            .iter()
            .filter(|s| s.project_path == project_path)
            .cloned()
            .collect())
    }

    fn delete(&self, session: &Session) -> Result<()> {
        lock(&self.sessions).retain(|s| s.id != session.id);
        lock(&self.deleted).push(session.id.clone());
        Ok(())
    }
}

impl SessionLauncher for FakeProvider {
    fn new_session_id(&self) -> SessionId {
        let mut next = lock(&self.next_id);
        *next += 1;
        SessionId::new(format!("{}-new-{}", self.id, *next))
    }

    fn command(&self, request: &LaunchRequest) -> Result<CommandSpec> {
        lock(&self.launches).push(request.clone());
        let mode = match &request.mode {
            LaunchMode::New(id) => format!("new:{id}"),
            LaunchMode::Resume(id) => format!("resume:{id}"),
        };
        Ok(CommandSpec::new(self.id)
            .arg(mode)
            .cwd(&request.project_path))
    }
}

impl HookInterpreter for FakeProvider {
    fn interpret(&self, event: &str, payload: &str) -> Option<StatusUpdate> {
        let status = match event {
            "start" => AgentStatus::InProgress,
            "stop" => AgentStatus::Done,
            "ask" => AgentStatus::NeedsInput,
            "idle" => AgentStatus::Idle,
            _ => return None,
        };
        Some(StatusUpdate {
            session_id: SessionId::new(payload),
            status,
        })
    }
}

impl RemoteControl for FakeProvider {
    fn toggle_input(&self) -> Vec<u8> {
        Self::TOGGLE.to_vec()
    }
}
