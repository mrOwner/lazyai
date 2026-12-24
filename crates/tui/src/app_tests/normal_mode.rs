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

fn in_normal_mode_of_a_talk() -> (Harness, domain::ProcessId) {
    let mut h = harness();
    h.host.set_history(HISTORY);
    let process = h.open_new_talk();
    h.press("ctrl+space");
    (h, process)
}

#[test]
fn ctrl_space_freezes_the_history_into_normal_mode() {
    let (h, process) = in_normal_mode_of_a_talk();

    let view = h.app.normal.as_ref().unwrap();
    assert_eq!(view.machine.grid().row_count(), HISTORY.len());
    assert_eq!(h.focus(), Focus::Session);
    assert!(h.host.written(process).is_empty());
}

#[test]
fn normal_mode_needs_a_running_session() {
    let mut h = harness();
    h.press("j 3 ctrl+space");

    assert!(h.app.normal.is_none());
}

#[test]
fn search_then_yiq_copies_the_quoted_text() {
    let (mut h, process) = in_normal_mode_of_a_talk();

    h.press("/");
    h.type_text("parse");
    h.press("enter y i q");

    assert_eq!(h.clipboard.copied(), ["parse_config"]);
    assert_eq!(h.flash(), "copied 12 characters");
    assert!(h.app.normal.is_some());
    assert!(h.host.written(process).is_empty());
}

fn cursor(h: &Harness) -> crate::normal_mode::Pos {
    h.app.normal.as_ref().unwrap().machine.cursor()
}

#[test]
fn s_labels_typed_text_and_a_label_jumps_there() {
    let (mut h, process) = in_normal_mode_of_a_talk();

    h.press("s");
    h.type_text("con");
    h.press("s");
    assert_eq!(cursor(&h), crate::normal_mode::Pos::new(1, 21));
    assert!(h.app.normal.as_ref().unwrap().jump.is_none());

    h.press("y i w");
    assert_eq!(h.clipboard.copied(), ["parse_config"]);
    assert!(h.host.written(process).is_empty());
}

#[test]
fn keys_typed_in_russian_jump_with_russian_labels_and_act_as_latin_keys() {
    let mut h = harness();
    h.host.set_history(&["привет мир", "прыжок тут", "❯ "]);
    let process = h.open_new_talk();
    h.press("ctrl+space ы");
    h.type_text("пр");

    let picker = h.app.normal.as_ref().unwrap().jump.as_ref().unwrap();
    let labels: Vec<_> = picker
        .targets
        .iter()
        .map(|t| t.label.map(|l| picker.layout.localize(l)))
        .collect();
    assert_eq!(labels, [Some('ф'), Some('в')]);

    h.press("в н н");

    assert_eq!(cursor(&h), crate::normal_mode::Pos::new(0, 0));
    assert_eq!(h.clipboard.copied(), ["привет мир\n"]);
    assert!(h.host.written(process).is_empty());
}

#[test]
fn letters_that_follow_a_match_extend_the_jump_text() {
    let (mut h, _) = in_normal_mode_of_a_talk();

    h.press("s c a");

    let picker = h.app.normal.as_ref().unwrap().jump.as_ref().unwrap();
    assert_eq!(picker.input.text(), "ca");
    assert_eq!(picker.targets.len(), 1);
}

#[test]
fn enter_jumps_to_the_nearest_match_and_esc_stays() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    let start = cursor(&h);

    h.press("s");
    h.type_text("con");
    h.press("esc");
    assert_eq!(cursor(&h), start);
    assert!(h.app.normal.is_some());

    h.press("s");
    h.type_text("con");
    h.press("enter");
    assert_eq!(cursor(&h), crate::normal_mode::Pos::new(2, 10));
}

#[test]
fn s_in_visual_mode_extends_the_selection() {
    let (mut h, _) = in_normal_mode_of_a_talk();

    h.press("v s");
    h.type_text("explain");
    h.press("enter y");

    assert_eq!(
        h.clipboard.copied()[0].lines().next(),
        Some("explain the bug")
    );
}

#[test]
fn search_for_missing_text_reports_it() {
    let (mut h, _) = in_normal_mode_of_a_talk();

    h.press("/");
    h.type_text("nowhere");
    h.press("enter");

    assert_eq!(h.flash(), "pattern not found");
}

#[test]
fn counts_repeat_motions() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    let start = h.app.normal.as_ref().unwrap().machine.cursor().row;

    h.press("2 k");

    assert_eq!(
        h.app.normal.as_ref().unwrap().machine.cursor().row,
        start - 2
    );
}

#[test]
fn zero_after_a_count_is_part_of_the_count() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    h.press("g g 1 0 j");

    assert_eq!(
        h.app.normal.as_ref().unwrap().machine.cursor().row,
        HISTORY.len() - 1
    );
}

#[test]
fn yy_copies_the_line_and_visual_line_quotes_into_claude() {
    let (mut h, process) = in_normal_mode_of_a_talk();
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

    assert!(h.app.normal.is_none());
    assert_eq!(
        h.host.written_text(process),
        "\x1b[200~> The call to \"parse_config\" fails\n> see src/config.rs:42 for details\n\n\x1b[201~"
    );
}

#[test]
fn hints_copy_the_labelled_text() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    h.press("f");
    let hints = h
        .app
        .normal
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
    assert!(h.app.normal.as_ref().unwrap().hints.is_none());
}

#[test]
fn uppercase_hint_label_quotes_instead_of_copying() {
    let (mut h, process) = in_normal_mode_of_a_talk();
    h.host.set_modes(InputModes {
        application_cursor: false,
        bracketed_paste: true,
    });
    h.press("f");
    let label = h.app.normal.as_ref().unwrap().hints.as_ref().unwrap().hints[0]
        .label
        .clone();
    let text = h.app.normal.as_ref().unwrap().hints.as_ref().unwrap().hints[0]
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
    let (mut h, _) = in_normal_mode_of_a_talk();
    h.press("f");

    h.type_text("9");

    assert!(h.app.normal.as_ref().unwrap().hints.is_none());
    assert!(h.clipboard.copied().is_empty());
}

#[test]
fn esc_returns_to_typing_and_q_to_the_lists() {
    let (mut h, process) = in_normal_mode_of_a_talk();

    h.press("esc");
    assert!(h.app.normal.is_none());
    assert_eq!(h.focus(), Focus::Session);
    h.press("x");
    assert_eq!(h.host.written(process), b"x".to_vec());

    h.press("ctrl+space q");
    assert!(h.app.normal.is_none());
    assert_eq!(h.focus(), Focus::Sessions);
}

#[test]
fn i_after_an_operator_means_inner_not_insert() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    h.press("g g j w w");

    h.press("y i w");

    assert!(h.app.normal.is_some());
    assert_eq!(h.clipboard.copied(), ["call"]);
}

#[test]
fn normal_mode_ends_when_the_session_exits() {
    let (mut h, process) = in_normal_mode_of_a_talk();

    h.exited(process);

    assert!(h.app.normal.is_none());
}

#[test]
fn gx_opens_the_path_under_the_cursor_relative_to_the_project() {
    let (mut h, process) = in_normal_mode_of_a_talk();
    h.press("g g j j w w");

    h.press("g x");

    assert_eq!(h.opener.opened(), ["/w/alpha/src/config.rs"]);
    assert!(h.app.normal.is_some());
    assert!(h.host.written(process).is_empty());
}

#[test]
fn gx_on_plain_text_opens_nothing_and_says_so() {
    let (mut h, _) = in_normal_mode_of_a_talk();
    h.press("g g");

    h.press("g x");

    assert!(h.opener.opened().is_empty());
    assert_eq!(h.flash(), "nothing to open under the cursor");
}

#[test]
fn gx_in_visual_mode_opens_the_selection() {
    let mut h = harness();
    h.host.set_history(&["see https://example.com/a", "❯ "]);
    h.open_new_talk();
    h.press("ctrl+space g g w v $ g x");

    assert_eq!(h.opener.opened(), ["https://example.com/a"]);
}
