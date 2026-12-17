use std::sync::Arc;

use domain::ports::Notifier;
use domain::{AgentStatus, Result, SessionId};

use crate::config::NotificationsConfig;
use crate::services::StatusChange;

/// What the user can see right now.
#[derive(Debug, Clone, Copy)]
pub struct Visibility<'a> {
    pub app_focused: bool,
    pub visible_session: Option<&'a SessionId>,
}

/// Sends a desktop notification when a session the user is not looking at needs attention.
pub struct NotificationService {
    notifier: Arc<dyn Notifier>,
    config: NotificationsConfig,
}

impl NotificationService {
    pub fn new(notifier: Arc<dyn Notifier>, config: NotificationsConfig) -> Self {
        Self { notifier, config }
    }

    pub fn should_notify(&self, change: &StatusChange, visibility: Visibility<'_>) -> bool {
        let wanted = match change.to {
            AgentStatus::Done => self.config.on_done,
            AgentStatus::NeedsInput => self.config.on_question,
            AgentStatus::Idle | AgentStatus::InProgress => false,
        };
        let seen = visibility.app_focused && visibility.visible_session == Some(&change.session_id);
        self.config.enabled && wanted && !seen
    }

    pub fn on_change(
        &self,
        change: &StatusChange,
        visibility: Visibility<'_>,
        project_name: &str,
        session_title: &str,
    ) -> Result<()> {
        if !self.should_notify(change, visibility) {
            return Ok(());
        }
        let what = match change.to {
            AgentStatus::NeedsInput => "needs your input",
            _ => "finished",
        };
        self.notifier.notify(
            &format!("lazyai · {project_name}"),
            &format!("{session_title} — {what}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use domain::testing::RecordingNotifier;

    use super::*;

    fn change(to: AgentStatus) -> StatusChange {
        StatusChange {
            session_id: SessionId::new("s"),
            from: AgentStatus::InProgress,
            to,
        }
    }

    fn service(config: NotificationsConfig) -> (Arc<RecordingNotifier>, NotificationService) {
        let notifier = Arc::new(RecordingNotifier::default());
        (notifier.clone(), NotificationService::new(notifier, config))
    }

    fn unfocused() -> Visibility<'static> {
        Visibility {
            app_focused: false,
            visible_session: None,
        }
    }

    #[test]
    fn notifies_when_app_is_unfocused_even_for_the_visible_session() {
        let (_, service) = service(NotificationsConfig::default());
        let id = SessionId::new("s");
        let visibility = Visibility {
            app_focused: false,
            visible_session: Some(&id),
        };

        assert!(service.should_notify(&change(AgentStatus::Done), visibility));
        assert!(service.should_notify(&change(AgentStatus::NeedsInput), visibility));
    }

    #[test]
    fn stays_quiet_for_the_session_on_screen() {
        let (_, service) = service(NotificationsConfig::default());
        let id = SessionId::new("s");
        let other = SessionId::new("other");
        let visible = Visibility {
            app_focused: true,
            visible_session: Some(&id),
        };
        let elsewhere = Visibility {
            app_focused: true,
            visible_session: Some(&other),
        };

        assert!(!service.should_notify(&change(AgentStatus::Done), visible));
        assert!(service.should_notify(&change(AgentStatus::Done), elsewhere));
    }

    #[test]
    fn never_notifies_about_work_starting_or_going_idle() {
        let (_, service) = service(NotificationsConfig::default());

        assert!(!service.should_notify(&change(AgentStatus::InProgress), unfocused()));
        assert!(!service.should_notify(&change(AgentStatus::Idle), unfocused()));
    }

    #[test]
    fn respects_each_config_switch() {
        let off = |f: fn(&mut NotificationsConfig)| {
            let mut config = NotificationsConfig::default();
            f(&mut config);
            service(config).1
        };
        let disabled = off(|c| c.enabled = false);
        let no_done = off(|c| c.on_done = false);
        let no_question = off(|c| c.on_question = false);

        assert!(!disabled.should_notify(&change(AgentStatus::Done), unfocused()));
        assert!(!disabled.should_notify(&change(AgentStatus::NeedsInput), unfocused()));
        assert!(!no_done.should_notify(&change(AgentStatus::Done), unfocused()));
        assert!(no_done.should_notify(&change(AgentStatus::NeedsInput), unfocused()));
        assert!(!no_question.should_notify(&change(AgentStatus::NeedsInput), unfocused()));
        assert!(no_question.should_notify(&change(AgentStatus::Done), unfocused()));
    }

    #[test]
    fn on_change_sends_project_and_session_in_the_text() {
        let (notifier, service) = service(NotificationsConfig::default());

        service
            .on_change(
                &change(AgentStatus::Done),
                unfocused(),
                "lazyai",
                "Fix tests",
            )
            .unwrap();
        service
            .on_change(
                &change(AgentStatus::NeedsInput),
                unfocused(),
                "lazyai",
                "Fix tests",
            )
            .unwrap();

        assert_eq!(
            notifier.sent(),
            [
                (
                    "lazyai · lazyai".to_string(),
                    "Fix tests — finished".to_string()
                ),
                (
                    "lazyai · lazyai".to_string(),
                    "Fix tests — needs your input".to_string()
                ),
            ]
        );
    }

    #[test]
    fn on_change_sends_nothing_when_not_needed() {
        let (notifier, service) = service(NotificationsConfig::default());

        service
            .on_change(&change(AgentStatus::InProgress), unfocused(), "p", "s")
            .unwrap();

        assert!(notifier.sent().is_empty());
    }
}
