use crate::ProviderId;

/// A provider hook call forwarded by `lazyai hook`. `origin` is the session id
/// lazyai launched the provider with, when the call came from such a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookMessage {
    pub provider: ProviderId,
    pub event: String,
    pub payload: String,
    pub origin: Option<String>,
}

impl HookMessage {
    /// Environment variable that carries `origin` from lazyai to the hook process.
    pub const ORIGIN_ENV: &'static str = "LAZYAI_SESSION";
}
