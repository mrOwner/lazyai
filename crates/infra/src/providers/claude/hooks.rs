use domain::ports::{HookInterpreter, StatusUpdate};
use domain::{AgentStatus, SessionId};
use serde_json::Value;

/// Claude hook events lazyai subscribes to.
pub const FORWARDED_EVENTS: [&str; 8] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Stop",
    "StopFailure",
    "Notification",
    "PermissionRequest",
    "SessionEnd",
];

const ASKING_NOTIFICATIONS: [&str; 3] = [
    "permission_prompt",
    "elicitation_dialog",
    "agent_needs_input",
];

pub struct ClaudeHooks;

impl HookInterpreter for ClaudeHooks {
    fn interpret(&self, event: &str, payload: &str) -> Option<StatusUpdate> {
        let payload: Value = serde_json::from_str(payload).ok()?;
        let status = match event {
            "UserPromptSubmit" | "PreToolUse" | "PostToolUse" => AgentStatus::InProgress,
            "Stop" | "StopFailure" => AgentStatus::Done,
            "PermissionRequest" => AgentStatus::NeedsInput,
            "Notification" if is_question(&payload) => AgentStatus::NeedsInput,
            "Notification" if is_idle_prompt(&payload) => AgentStatus::Idle,
            "SessionEnd" => AgentStatus::Idle,
            _ => return None,
        };
        let session_id = payload.get("session_id")?.as_str()?;
        Some(StatusUpdate {
            session_id: SessionId::new(session_id),
            status,
        })
    }
}

fn is_idle_prompt(payload: &Value) -> bool {
    payload.get("notification_type").and_then(Value::as_str) == Some("idle_prompt")
}

fn is_question(payload: &Value) -> bool {
    let field = |key: &str| payload.get(key).and_then(Value::as_str).unwrap_or_default();
    match field("notification_type") {
        "" => field("message").to_lowercase().contains("permission"),
        kind => ASKING_NOTIFICATIONS.contains(&kind),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(event: &str, payload: &str) -> Option<AgentStatus> {
        ClaudeHooks.interpret(event, payload).map(|u| u.status)
    }

    #[test]
    fn maps_turn_lifecycle_events() {
        let p = r#"{"session_id":"s1"}"#;
        assert_eq!(status("UserPromptSubmit", p), Some(AgentStatus::InProgress));
        assert_eq!(status("PostToolUse", p), Some(AgentStatus::InProgress));
        assert_eq!(status("Stop", p), Some(AgentStatus::Done));
        assert_eq!(status("StopFailure", p), Some(AgentStatus::Done));
        assert_eq!(
            status("PermissionRequest", p),
            Some(AgentStatus::NeedsInput)
        );
        assert_eq!(status("SessionEnd", p), Some(AgentStatus::Idle));
        assert_eq!(status("SessionStart", p), None);
        assert_eq!(
            ClaudeHooks.interpret("Stop", p).unwrap().session_id,
            SessionId::new("s1")
        );
    }

    #[test]
    fn notifications_count_as_questions_only_when_claude_asks() {
        let typed = |kind: &str| format!(r#"{{"session_id":"s","notification_type":"{kind}"}}"#);
        assert_eq!(
            status("Notification", &typed("permission_prompt")),
            Some(AgentStatus::NeedsInput)
        );
        assert_eq!(
            status("Notification", &typed("elicitation_dialog")),
            Some(AgentStatus::NeedsInput)
        );
        assert_eq!(
            status("Notification", &typed("idle_prompt")),
            Some(AgentStatus::Idle)
        );
        assert_eq!(status("Notification", &typed("auth_success")), None);
        assert_eq!(
            status(
                "Notification",
                r#"{"session_id":"s","message":"Claude needs your permission to use Bash"}"#
            ),
            Some(AgentStatus::NeedsInput)
        );
    }

    #[test]
    fn malformed_payload_is_ignored() {
        assert_eq!(status("Stop", "not json"), None);
        assert_eq!(status("Stop", "{}"), None);
    }
}
