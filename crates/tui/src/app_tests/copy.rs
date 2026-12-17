use domain::ports::InputModes;

use crate::app::Focus;

use super::harness::{Harness, harness};

const HISTORY: &[&str] = &[
    "> explain the bug",
    "⏺ The call to \"parse_config\" fails",
    "  see src/config.rs:42 for details",
    "",
    "❯ ",
];

fn in_copy_mode() -> (Harness, domain::ProcessId) {
    let mut h = harness();
    h.host.set_history(HISTORY);
    let process = h.open_new_talk();
    h.press("ctrl+space");
    (h, process)
}

#[test]
fn ctrl_space_freezes_the_history_into_copy_mode() {
    let (h, process) = in_copy_mode();

    let view = h.app.copy.as_ref().unwrap();
    assert_eq!(view.machine.grid().row_count(), HISTORY.len());
    assert_eq!(h.focus(), Focus::Session);
    assert!(h.host.written(process).is_empty());
}

#[test]
fn copy_mode_needs_a_running_session() {
    let mut h = harness();
    h.press("j 3 ctrl+space");

    assert!(h.app.copy.is_none());
}

#[test]
fn search_then_yiq_copies_the_quoted_text() {
    let (mut h, process) = in_copy_mode();

    h.press("/");
    h.type_text("parse");
    h.press("enter y i q");

    assert_eq!(h.clipboard.copied(), ["parse_config"]);
    assert_eq!(h.flash(), "copied 12 characters");
    assert!(h.app.copy.is_some());
    assert!(h.host.written(process).is_empty());
}

#[test]
fn search_for_missing_text_reports_it() {
    let (mut h, _) = in_copy_mode();

    h.press("/");
    h.type_text("nowhere");
    h.press("enter");

    assert_eq!(h.flash(), "pattern not found");
}

#[test]
fn counts_repeat_motions() {
    let (mut h, _) = in_copy_mode();
    let start = h.app.copy.as_ref().unwrap().machine.cursor().row;

    h.press("2 k");

    assert_eq!(h.app.copy.as_ref().unwrap().machine.cursor().row, start - 2);
}

#[test]
fn zero_after_a_count_is_part_of_the_count() {
    let (mut h, _) = in_copy_mode();
    h.press("g g 1 0 j");

    assert_eq!(
        h.app.copy.as_ref().unwrap().machine.cursor().row,
        HISTORY.len() - 1
    );
}

#[test]
fn yy_copies_the_line_and_visual_line_quotes_into_claude() {
    let (mut h, process) = in_copy_mode();
    h.host.set_modes(InputModes {
        application_cursor: false,
        bracketed_paste: true,
    });
    h.press("g g j");

    h.press("y y");
    assert_eq!(
        h.clipboard.copied(),
        ["⏺ The call to \"parse_config\" fails\n"]
    );

    h.press("V j >");

    assert!(h.app.copy.is_none());
    assert_eq!(
        h.host.written_text(process),
        "\x1b[200~> The call to \"parse_config\" fails\n> see src/config.rs:42 for details\n\n\x1b[201~"
    );
}

#[test]
fn hints_copy_the_labelled_text() {
    let (mut h, _) = in_copy_mode();
    h.press("f");
    let hints = h
        .app
        .copy
        .as_ref()
        .unwrap()
        .hints
        .as_ref()
        .unwrap()
        .hints
        .clone();
    let hint = hints.iter().find(|h| h.text == "src/config.rs:42").unwrap();

    h.type_text(&hint.label);

    assert_eq!(h.clipboard.copied(), ["src/config.rs:42"]);
    assert!(h.app.copy.as_ref().unwrap().hints.is_none());
}

#[test]
fn uppercase_hint_label_quotes_instead_of_copying() {
    let (mut h, process) = in_copy_mode();
    h.host.set_modes(InputModes {
        application_cursor: false,
        bracketed_paste: true,
    });
    h.press("f");
    let label = h.app.copy.as_ref().unwrap().hints.as_ref().unwrap().hints[0]
        .label
        .clone();
    let text = h.app.copy.as_ref().unwrap().hints.as_ref().unwrap().hints[0]
        .text
        .clone();

    h.type_text(&label.to_uppercase());

    assert!(h.clipboard.copied().is_empty());
    assert_eq!(
        h.host.written_text(process),
        format!("\x1b[200~> {text}\n\n\x1b[201~")
    );
}

#[test]
fn unknown_hint_label_dismisses_the_hints() {
    let (mut h, _) = in_copy_mode();
    h.press("f");

    h.type_text("9");

    assert!(h.app.copy.as_ref().unwrap().hints.is_none());
    assert!(h.clipboard.copied().is_empty());
}

#[test]
fn esc_returns_to_typing_and_q_to_the_lists() {
    let (mut h, process) = in_copy_mode();

    h.press("esc");
    assert!(h.app.copy.is_none());
    assert_eq!(h.focus(), Focus::Session);
    h.press("x");
    assert_eq!(h.host.written(process), b"x".to_vec());

    h.press("ctrl+space q");
    assert!(h.app.copy.is_none());
    assert_eq!(h.focus(), Focus::Sessions);
}

#[test]
fn i_after_an_operator_means_inner_not_insert() {
    let (mut h, _) = in_copy_mode();
    h.press("g g j w w");

    h.press("y i w");

    assert!(h.app.copy.is_some());
    assert_eq!(h.clipboard.copied(), ["call"]);
}

#[test]
fn copy_mode_ends_when_the_session_exits() {
    let (mut h, process) = in_copy_mode();

    h.exited(process);

    assert!(h.app.copy.is_none());
}
