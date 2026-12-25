use ratatui::crossterm::event::MouseEventKind::{ScrollDown, ScrollUp};

use crate::app::Focus;

use super::harness::{Harness, embedded_editor, harness, harness_with_editors};

const OVER_SESSION: (u16, u16) = (50, 10);
const OVER_LISTS: (u16, u16) = (5, 5);

fn talk_with_long_history() -> (Harness, domain::ProcessId) {
    let mut h = harness();
    let lines: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    h.host.set_history(&lines);
    let process = h.open_new_talk();
    (h, process)
}

fn top(h: &Harness) -> usize {
    h.app.normal.as_ref().unwrap().machine.viewport().top
}

#[test]
fn wheel_over_the_session_scrolls_its_history_instead_of_sending_arrows() {
    let (mut h, process) = talk_with_long_history();
    let (x, y) = OVER_SESSION;

    h.wheel(ScrollUp, x, y);
    h.wheel(ScrollUp, x, y);
    assert_eq!(top(&h), 4);
    h.wheel(ScrollDown, x, y);
    assert_eq!(top(&h), 7);

    h.wheel(ScrollDown, x, y);
    assert!(h.app.normal.is_none());
    assert_eq!(h.focus(), Focus::Session);
    assert!(h.host.written(process).is_empty());
}

#[test]
fn wheel_down_neither_enters_nor_leaves_normal_mode_entered_by_keys() {
    let (mut h, _) = talk_with_long_history();
    let (x, y) = OVER_SESSION;

    h.wheel(ScrollDown, x, y);
    assert!(h.app.normal.is_none());

    h.press("ctrl+space");
    h.wheel(ScrollUp, x, y);
    h.wheel(ScrollDown, x, y);
    assert!(h.app.normal.is_some());
}

#[test]
fn wheel_back_to_the_bottom_keeps_a_visual_selection() {
    let (mut h, _) = talk_with_long_history();
    let (x, y) = OVER_SESSION;

    h.wheel(ScrollUp, x, y);
    h.press("v");
    h.wheel(ScrollDown, x, y);

    assert!(h.app.normal.is_some());
}

#[test]
fn wheel_over_the_session_from_the_lists_focuses_it() {
    let (mut h, _) = talk_with_long_history();
    h.press("ctrl+h");
    let (x, y) = OVER_SESSION;

    h.wheel(ScrollUp, x, y);

    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(top(&h), 7);
}

#[test]
fn wheel_over_the_lists_moves_the_selection() {
    let mut h = harness();
    h.press("1");
    let (x, y) = OVER_LISTS;

    h.wheel(ScrollDown, x, y);
    assert_eq!(h.selected_project(), "beta");
    h.wheel(ScrollUp, x, y);
    assert_eq!(h.selected_project(), "alpha");
}

#[test]
fn wheel_in_an_embedded_editor_sends_arrows() {
    let mut h = harness_with_editors(embedded_editor());
    h.open_new_talk();
    h.press("ctrl+space q 1 e");
    let editor = h.app.embedded.unwrap();

    h.wheel(ScrollUp, 50, 10);
    h.wheel(ScrollDown, 50, 10);

    assert_eq!(h.host.written(editor), b"\x1b[A\x1b[B".to_vec());
}

#[test]
fn wheel_over_a_previewed_session_scrolls_that_session() {
    let mut h = harness();
    let lines: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    h.host.set_history(&lines);
    let new_talk = h.open_new_talk();
    h.press("ctrl+space q j enter");
    h.press("ctrl+space q k");
    let (x, y) = OVER_SESSION;

    h.wheel(ScrollUp, x, y);

    assert_eq!(h.active_process(), new_talk);
    assert_eq!(h.app.normal.as_ref().unwrap().process, new_talk);
    assert_eq!(top(&h), 7);
}
