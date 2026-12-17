use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use domain::{HookMessage, ProviderId};
use infra::ipc::HookServer;

const DEFAULT_CONFIG: &str = include_str!("../assets/default_config.toml");

fn lazyai(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lazyai"));
    command
        .args(args)
        .env_remove("LAZYAI_CONFIG")
        .stdin(Stdio::null());
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("lazyai runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_config() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("config.toml");
    let text = path.display().to_string();
    (dir, text)
}

#[test]
fn config_path_prints_the_explicit_file() {
    let output = lazyai(&["config", "path", "--config", "/x/y.toml"], &[]);

    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "/x/y.toml");
}

#[test]
fn config_path_defaults_to_xdg_config_home() {
    let output = lazyai(&["config", "path"], &[("XDG_CONFIG_HOME", "/cfg")]);

    assert_eq!(stdout(&output).trim(), "/cfg/lazyai/config.toml");
}

#[test]
fn config_init_writes_the_documented_defaults_and_refuses_to_overwrite() {
    let (_dir, path) = temp_config();

    let first = lazyai(&["config", "init", "--config", &path], &[]);
    assert!(first.status.success());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);

    std::fs::write(&path, "# mine").unwrap();
    let second = lazyai(&["config", "init", "--config", &path], &[]);
    assert!(!second.status.success());
    assert!(String::from_utf8_lossy(&second.stderr).contains("--force"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine");

    let forced = lazyai(&["config", "init", "--force", "--config", &path], &[]);
    assert!(forced.status.success());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
}

#[test]
fn config_edit_creates_the_file_and_runs_the_editor_on_it() {
    let (dir, path) = temp_config();
    let marker = dir.path().join("edited");
    let script = dir.path().join("editor.sh");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho \"$1\" > {}\n", marker.display()),
    )
    .unwrap();
    make_executable(&script);

    let output = lazyai(
        &["config", "edit", "--config", &path],
        &[("VISUAL", &script.display().to_string())],
    );

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
    assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), path);
}

#[test]
fn config_edit_reports_a_failing_editor() {
    let (_dir, path) = temp_config();

    let output = lazyai(
        &["config", "edit", "--config", &path],
        &[("VISUAL", "false")],
    );

    assert!(!output.status.success());
}

#[test]
fn completions_and_man_page_are_generated() {
    let zsh = lazyai(&["completions", "zsh"], &[]);
    let fish = lazyai(&["completions", "fish"], &[]);
    let man = lazyai(&["man"], &[]);

    assert!(stdout(&zsh).starts_with("#compdef lazyai"));
    assert!(stdout(&fish).contains("complete -c lazyai"));
    assert!(stdout(&man).contains(".TH lazyai"));
}

#[test]
fn invalid_config_stops_startup_with_the_file_and_the_problem() {
    let (_dir, path) = temp_config();
    std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
    std::fs::write(&path, "[keys.projects]\nadd_project = \"hyper+x\"\n").unwrap();
    let state = tempfile::tempdir().unwrap();

    let output = lazyai(
        &["--config", &path],
        &[("XDG_STATE_HOME", &state.path().display().to_string())],
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains(&path), "{stderr}");
    assert!(stderr.contains("keys.projects.add_project"), "{stderr}");
}

#[test]
fn hook_forwards_stdin_event_and_origin_to_the_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("h.sock");
    let (sender, received) = mpsc::channel();
    let _server = HookServer::start(
        socket.clone(),
        Arc::new(move |message| {
            let _ = sender.send(message);
        }),
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_lazyai"))
        .args([
            "hook",
            "--socket",
            &socket.display().to_string(),
            "claude",
            "Stop",
        ])
        .env(HookMessage::ORIGIN_ENV, "lazyai-session")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"abc"}"#)
        .unwrap();
    assert!(child.wait().unwrap().success());

    let message = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        message,
        HookMessage {
            provider: ProviderId::new("claude"),
            event: "Stop".into(),
            payload: r#"{"session_id":"abc"}"#.into(),
            origin: Some("lazyai-session".into()),
        }
    );
}

#[test]
fn hook_never_fails_the_caller_when_lazyai_is_gone() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lazyai"))
        .args(["hook", "--socket", "/nonexistent/h.sock", "claude", "Stop"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"{}").unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("lazyai hook"));
}

fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
