use std::path::PathBuf;

use crate::app::Focus;

use super::harness::{embedded_editor, harness, harness_with_editors};

#[test]
fn ctrl_slash_starts_a_shell_in_the_project_and_focuses_it() {
    let mut h = harness();

    h.press("ctrl+/");

    let (process, spec, size) = h.host.spawned().remove(0);
    assert_eq!(spec.cwd, Some(PathBuf::from("/w/alpha")));
    assert_eq!(spec.program, "/bin/sh");
    assert_eq!(size, h.app.terminal_size());
    assert!(h.app.terminal_open);
    assert_eq!(h.focus(), Focus::Terminal);
    assert_eq!(h.app.terminal_process(), Some(process));
}

#[test]
fn keys_in_the_terminal_go_to_the_shell() {
    let mut h = harness();
    h.press("ctrl+/");
    let shell = h.app.terminal_process().unwrap();

    h.type_text("ls");
    h.press("enter q ctrl+d");

    assert_eq!(h.host.written(shell), b"ls\rq\x04".to_vec());
}

#[test]
fn ctrl_slash_hides_the_terminal_without_killing_it_and_reopens_the_same_shell() {
    let mut h = harness();
    h.press("2 ctrl+/");
    let shell = h.app.terminal_process().unwrap();

    h.press("ctrl+/");
    assert!(!h.app.terminal_open);
    assert_eq!(h.focus(), Focus::Sessions);
    assert!(h.host.killed().is_empty());

    h.press("ctrl+/");
    assert!(h.app.terminal_open);
    assert_eq!(h.app.terminal_process(), Some(shell));
    assert_eq!(h.host.spawned().len(), 1);
}

#[test]
fn ctrl_slash_from_the_session_pane_is_not_sent_to_claude() {
    let mut h = harness();
    let claude = h.open_new_talk();

    h.press("ctrl+/");

    assert!(h.host.written(claude).is_empty());
    assert_eq!(h.focus(), Focus::Terminal);
    h.press("ctrl+/");
    assert_eq!(h.focus(), Focus::Session);
}

#[test]
fn exited_shell_closes_the_terminal_and_returns_focus() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+/");
    let shell = h.app.terminal_process().unwrap();

    h.exited(shell);

    assert!(!h.app.terminal_open);
    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(h.app.terminal_process(), None);
}

#[test]
fn each_project_has_its_own_shell() {
    let mut h = harness();
    h.press("ctrl+/");
    let alpha = h.app.terminal_process().unwrap();
    h.press("ctrl+/ j ctrl+/");

    let beta = h.app.terminal_process().unwrap();

    assert_ne!(alpha, beta);
    assert_eq!(h.host.spawned()[1].1.cwd, Some(PathBuf::from("/w/beta")));
}

#[test]
fn embedded_editor_takes_all_keys_until_it_exits() {
    let mut h = harness_with_editors(embedded_editor());

    h.press("e");
    let editor = h.app.embedded.unwrap();
    h.press("q ctrl+/ esc");

    assert_eq!(h.host.written(editor), b"q\x1f\x1b".to_vec());
    assert!(!h.app.quit);
    assert!(!h.app.terminal_open);
    assert_eq!(h.host.spawned()[0].2, h.app.full_size());

    h.exited(editor);
    assert!(h.app.embedded.is_none());
    h.press("q");
    assert!(h.app.quit);
}

#[test]
fn normal_mode_in_the_terminal_yanks_shell_output_without_typing_into_it() {
    let mut h = harness();
    h.host
        .set_history(&["$ cargo build", "error: linker failed"]);
    h.press("ctrl+/");
    let shell = h.app.terminal_process().unwrap();

    h.press("ctrl+space y i W");

    assert_eq!(h.clipboard.copied(), ["error:"]);
    assert!(h.host.written(shell).is_empty());
    assert_eq!(h.focus(), Focus::Terminal);
    assert!(h.app.normal.is_some());

    h.press("ctrl+space");
    h.type_text("ls");
    assert!(h.app.normal.is_none());
    assert_eq!(h.host.written(shell), b"ls".to_vec());
}

#[test]
fn quote_in_terminal_normal_mode_goes_into_the_shell() {
    let mut h = harness();
    h.host.set_history(&["hello"]);
    h.press("ctrl+/");
    let shell = h.app.terminal_process().unwrap();

    h.press("ctrl+space > >");

    assert_eq!(h.host.written_text(shell), "> hello\r\r");
    assert!(h.app.normal.is_none());
}

#[test]
fn ctrl_slash_from_session_normal_mode_opens_the_terminal() {
    let mut h = harness();
    let claude = h.open_new_talk();
    h.press("ctrl+space");

    h.press("ctrl+/");

    assert!(h.app.terminal_open);
    assert_eq!(h.focus(), Focus::Terminal);
    assert!(h.host.written(claude).is_empty());
    h.type_text("x");
    assert_eq!(
        h.host.written(h.app.terminal_process().unwrap()),
        b"x".to_vec()
    );
}

#[test]
fn ctrl_with_the_slash_key_of_russian_pc_opens_the_terminal_in_english() {
    let mut h = harness();
    h.open_new_talk();
    assert_eq!(h.layout.selected().last().map(String::as_str), Some("ru"));

    h.press("ctrl+.");

    assert!(h.app.terminal_open);
    assert_eq!(h.focus(), Focus::Terminal);
    assert_eq!(h.layout.selected().last().map(String::as_str), Some("en"));
}
