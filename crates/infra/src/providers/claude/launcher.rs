use std::borrow::Cow;

use domain::ports::{HookBridge, LaunchMode, LaunchRequest, SessionLauncher};
use domain::{CommandSpec, DomainError, Result, SessionId};
use serde_json::{Map, Value, json};

use super::hooks::FORWARDED_EVENTS;
use super::provider::PROVIDER_ID;

pub struct ClaudeLauncher {
    command: String,
    extra_args: Vec<String>,
}

impl ClaudeLauncher {
    pub fn new(command: String, extra_args: Vec<String>) -> Self {
        Self {
            command,
            extra_args,
        }
    }
}

impl SessionLauncher for ClaudeLauncher {
    fn new_session_id(&self) -> SessionId {
        SessionId::new(uuid::Uuid::new_v4().to_string())
    }

    fn command(&self, request: &LaunchRequest) -> Result<CommandSpec> {
        let mut spec = CommandSpec::new(&self.command).cwd(&request.project_path);
        spec = match &request.mode {
            LaunchMode::New(id) => spec.args(["--session-id", id.as_str()]),
            LaunchMode::Resume(id) => spec.args(["--resume", id.as_str()]),
        };
        if request.remote_control {
            spec = spec.arg("--remote-control");
        }
        spec = spec.args(self.extra_args.iter().cloned());
        if let Some(bridge) = &request.hook_bridge {
            spec = spec.args(["--settings".to_string(), hook_settings(bridge)?]);
        }
        Ok(spec)
    }
}

fn hook_settings(bridge: &HookBridge) -> Result<String> {
    let quote = |text: String| {
        shlex::try_quote(&text)
            .map(Cow::into_owned)
            .map_err(|err| DomainError::External(format!("cannot quote {text}: {err}")))
    };
    let program = quote(bridge.program.to_string_lossy().into_owned())?;
    let socket = quote(bridge.socket.to_string_lossy().into_owned())?;
    let hooks: Map<String, Value> = FORWARDED_EVENTS
        .iter()
        .map(|event| {
            let command = format!("{program} hook --socket {socket} {PROVIDER_ID} {event}");
            let entry =
                json!([{ "matcher": "", "hooks": [{ "type": "command", "command": command }] }]);
            (event.to_string(), entry)
        })
        .collect();
    Ok(json!({ "hooks": hooks }).to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn request(
        mode: LaunchMode,
        remote_control: bool,
        hook_bridge: Option<HookBridge>,
    ) -> LaunchRequest {
        LaunchRequest {
            project_path: PathBuf::from("/work/demo"),
            mode,
            remote_control,
            hook_bridge,
        }
    }

    fn launcher() -> ClaudeLauncher {
        ClaudeLauncher::new("claude".into(), vec!["--model".into(), "opus".into()])
    }

    #[test]
    fn new_session_uses_session_id_remote_control_and_extra_args() {
        let spec = launcher()
            .command(&request(LaunchMode::New(SessionId::new("abc")), true, None))
            .unwrap();
        assert_eq!(spec.program, "claude");
        assert_eq!(
            spec.args,
            ["--session-id", "abc", "--remote-control", "--model", "opus"]
        );
        assert_eq!(spec.cwd, Some(PathBuf::from("/work/demo")));
    }

    #[test]
    fn resume_uses_resume_flag() {
        let spec = launcher()
            .command(&request(
                LaunchMode::Resume(SessionId::new("abc")),
                false,
                None,
            ))
            .unwrap();
        assert_eq!(&spec.args[..2], ["--resume", "abc"]);
    }

    #[test]
    fn hook_bridge_adds_settings_with_a_quoted_command_per_event() {
        let bridge = HookBridge {
            program: PathBuf::from("/opt/my apps/lazyai"),
            socket: PathBuf::from("/s/hook-1.sock"),
        };
        let spec = launcher()
            .command(&request(
                LaunchMode::New(SessionId::new("abc")),
                false,
                Some(bridge),
            ))
            .unwrap();
        let index = spec.args.iter().position(|a| a == "--settings").unwrap();
        let settings: Value = serde_json::from_str(&spec.args[index + 1]).unwrap();

        let stop = settings["hooks"]["Stop"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(
            stop,
            "'/opt/my apps/lazyai' hook --socket /s/hook-1.sock claude Stop"
        );
        for event in FORWARDED_EVENTS {
            assert!(settings["hooks"].get(event).is_some(), "{event}");
        }
    }

    #[test]
    fn injected_hook_settings_come_after_the_users_extra_args() {
        let bridge = HookBridge {
            program: PathBuf::from("/bin/lazyai"),
            socket: PathBuf::from("/tmp/h.sock"),
        };
        let launcher = ClaudeLauncher::new("claude".into(), vec!["--settings".into(), "{}".into()]);

        let spec = launcher
            .command(&request(
                LaunchMode::New(SessionId::new("s")),
                false,
                Some(bridge),
            ))
            .unwrap();

        let settings: Vec<_> = spec
            .args
            .iter()
            .enumerate()
            .filter(|(_, a)| *a == "--settings")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(settings.len(), 2);
        assert!(spec.args[settings[1] + 1].contains("hook --socket"));
    }
}
