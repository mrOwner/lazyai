//! Core entities and ports of lazyai. No IO lives here.

pub mod error;
pub mod hook;
pub mod ids;
pub mod ports;
pub mod process;
pub mod project;
pub mod screen;
pub mod session;
pub mod status;
#[cfg(feature = "testing")]
pub mod testing;

pub use error::{DomainError, Result};
pub use hook::HookMessage;
pub use ids::{ProcessId, ProjectId, ProviderId, SessionId};
pub use process::{CommandSpec, ProcessEvent, TermSize};
pub use project::Project;
pub use screen::{Cell, CellStyle, Color, Screen};
pub use session::Session;
pub use status::AgentStatus;
