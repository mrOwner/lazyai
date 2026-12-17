use std::collections::HashMap;

use domain::{AgentStatus, HookMessage, SessionId};

use crate::ProviderRegistry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusChange {
    pub session_id: SessionId,
    pub from: AgentStatus,
    pub to: AgentStatus,
}

/// Live status of every session, driven by provider hooks.
pub struct StatusTracker {
    registry: ProviderRegistry,
    statuses: HashMap<SessionId, AgentStatus>,
}

impl StatusTracker {
    pub fn new(registry: ProviderRegistry) -> Self {
        Self {
            registry,
            statuses: HashMap::new(),
        }
    }

    pub fn apply(&mut self, message: &HookMessage) -> Option<StatusChange> {
        let provider = self.registry.get(&message.provider).ok()?;
        let update = provider
            .hooks()?
            .interpret(&message.event, &message.payload)?;
        let session_id = message
            .origin
            .as_deref()
            .map(SessionId::new)
            .unwrap_or(update.session_id);
        self.set(session_id, update.status)
    }

    /// Session id the provider reported in the hook, which differs from the
    /// origin once the provider switched transcripts.
    pub fn reported_session(&self, message: &HookMessage) -> Option<SessionId> {
        let provider = self.registry.get(&message.provider).ok()?;
        let update = provider
            .hooks()?
            .interpret(&message.event, &message.payload)?;
        Some(update.session_id)
    }

    pub fn status(&self, id: &SessionId) -> AgentStatus {
        self.statuses.get(id).copied().unwrap_or_default()
    }

    /// The user looked at the session: a finished turn no longer needs attention.
    pub fn acknowledge(&mut self, id: &SessionId) {
        if self.status(id) == AgentStatus::Done {
            self.statuses.insert(id.clone(), AgentStatus::Idle);
        }
    }

    pub fn forget(&mut self, id: &SessionId) {
        self.statuses.remove(id);
    }

    fn set(&mut self, session_id: SessionId, to: AgentStatus) -> Option<StatusChange> {
        let from = self.status(&session_id);
        if to == AgentStatus::Idle && from == AgentStatus::Done {
            return None;
        }
        self.statuses.insert(session_id.clone(), to);
        (from != to).then_some(StatusChange {
            session_id,
            from,
            to,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use domain::ProviderId;
    use domain::testing::FakeProvider;

    use super::*;

    fn tracker() -> StatusTracker {
        let mut registry = ProviderRegistry::default();
        registry.register(Arc::new(FakeProvider::new("fake")));
        StatusTracker::new(registry)
    }

    fn message(event: &str, payload: &str, origin: Option<&str>) -> HookMessage {
        HookMessage {
            provider: ProviderId::new("fake"),
            event: event.into(),
            payload: payload.into(),
            origin: origin.map(Into::into),
        }
    }

    fn id(text: &str) -> SessionId {
        SessionId::new(text)
    }

    #[test]
    fn reports_each_real_transition_with_its_previous_status() {
        let mut tracker = tracker();

        let started = tracker.apply(&message("start", "s1", None)).unwrap();
        let asked = tracker.apply(&message("ask", "s1", None)).unwrap();
        let stopped = tracker.apply(&message("stop", "s1", None)).unwrap();

        assert_eq!(
            started,
            StatusChange {
                session_id: id("s1"),
                from: AgentStatus::Idle,
                to: AgentStatus::InProgress
            }
        );
        assert_eq!(
            (asked.from, asked.to),
            (AgentStatus::InProgress, AgentStatus::NeedsInput)
        );
        assert_eq!(
            (stopped.from, stopped.to),
            (AgentStatus::NeedsInput, AgentStatus::Done)
        );
        assert_eq!(tracker.status(&id("s1")), AgentStatus::Done);
    }

    #[test]
    fn repeated_status_is_not_a_change() {
        let mut tracker = tracker();
        tracker.apply(&message("start", "s1", None));

        assert_eq!(tracker.apply(&message("start", "s1", None)), None);
    }

    #[test]
    fn ignores_unknown_events_and_unknown_providers() {
        let mut tracker = tracker();
        let mut foreign = message("start", "s1", None);
        foreign.provider = ProviderId::new("other");

        assert_eq!(tracker.apply(&message("unknown", "s1", None)), None);
        assert_eq!(tracker.apply(&foreign), None);
        assert_eq!(tracker.status(&id("s1")), AgentStatus::Idle);
    }

    #[test]
    fn origin_overrides_the_provider_session_id() {
        let mut tracker = tracker();

        let change = tracker
            .apply(&message("stop", "provider-id", Some("lazyai-id")))
            .unwrap();

        assert_eq!(change.session_id, id("lazyai-id"));
        assert_eq!(tracker.status(&id("lazyai-id")), AgentStatus::Done);
        assert_eq!(tracker.status(&id("provider-id")), AgentStatus::Idle);
    }

    #[test]
    fn acknowledge_clears_done_only() {
        let mut tracker = tracker();
        tracker.apply(&message("stop", "done", None));
        tracker.apply(&message("start", "busy", None));
        tracker.apply(&message("ask", "asking", None));

        for session in ["done", "busy", "asking"] {
            tracker.acknowledge(&id(session));
        }

        assert_eq!(tracker.status(&id("done")), AgentStatus::Idle);
        assert_eq!(tracker.status(&id("busy")), AgentStatus::InProgress);
        assert_eq!(tracker.status(&id("asking")), AgentStatus::NeedsInput);
    }

    #[test]
    fn forget_resets_to_idle_so_a_restart_is_reported_again() {
        let mut tracker = tracker();
        tracker.apply(&message("start", "s1", None));

        tracker.forget(&id("s1"));

        assert_eq!(tracker.status(&id("s1")), AgentStatus::Idle);
        assert!(tracker.apply(&message("start", "s1", None)).is_some());
    }

    #[test]
    fn reported_session_is_the_provider_id_from_the_payload() {
        let tracker = tracker();

        assert_eq!(
            tracker.reported_session(&message("stop", "provider-id", Some("origin"))),
            Some(id("provider-id"))
        );
        assert_eq!(
            tracker.reported_session(&message("unknown", "x", None)),
            None
        );
    }

    #[test]
    fn a_settled_prompt_clears_busy_and_asking_but_keeps_done_for_the_user() {
        let mut tracker = tracker();
        tracker.apply(&message("start", "busy", None));
        tracker.apply(&message("ask", "asking", None));
        tracker.apply(&message("stop", "done", None));

        for session in ["busy", "asking", "done"] {
            tracker.apply(&message("idle", session, None));
        }

        assert_eq!(tracker.status(&id("busy")), AgentStatus::Idle);
        assert_eq!(tracker.status(&id("asking")), AgentStatus::Idle);
        assert_eq!(tracker.status(&id("done")), AgentStatus::Done);
    }
}
