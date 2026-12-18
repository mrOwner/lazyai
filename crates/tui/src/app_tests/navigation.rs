use crate::app::Focus;

use super::harness::harness;

#[test]
fn starts_on_projects_with_the_first_project_and_its_sessions_newest_first() {
    let h = harness();

    assert_eq!(h.focus(), Focus::Projects);
    assert_eq!(h.project_names(), ["alpha", "beta"]);
    assert_eq!(h.session_titles(), ["new talk", "old talk"]);
}

#[test]
fn moving_between_projects_reloads_their_sessions() {
    let mut h = harness();

    h.press("j");
    assert_eq!(h.selected_project(), "beta");
    assert!(h.session_titles().is_empty());

    h.press("k");
    assert_eq!(h.selected_project(), "alpha");
    assert_eq!(h.session_titles().len(), 2);
}

#[test]
fn list_moves_stop_at_the_edges_and_jump_with_g_g_home_shift_g_and_end() {
    let mut h = harness();

    h.press("k");
    assert_eq!(h.selected_project(), "alpha");
    h.press("G");
    assert_eq!(h.selected_project(), "beta");
    h.press("j");
    assert_eq!(h.selected_project(), "beta");
    h.press("g g");
    assert_eq!(h.selected_project(), "alpha");
    h.press("end");
    assert_eq!(h.selected_project(), "beta");
    h.press("home");
    assert_eq!(h.selected_project(), "alpha");
    assert!(h.editors.launched().is_empty());
}

#[test]
fn ctrl_g_opens_lazygit_of_the_selected_project_full_screen() {
    let mut h = harness();
    h.press("j");

    h.press("ctrl+g");

    assert_eq!(
        h.editors.launched(),
        [("lazygit".to_string(), std::path::PathBuf::from("/w/beta"))]
    );
    let (process, spec, _) = h.host.spawned().remove(0);
    assert_eq!(spec.program, "lazygit");
    assert_eq!(h.app.embedded, Some(process));
    h.press("q");
    assert_eq!(h.host.written(process), b"q".to_vec());
    assert!(!h.app.quit);
}

#[test]
fn number_keys_focus_panes_and_enter_on_a_project_focuses_its_sessions() {
    let mut h = harness();

    h.press("2");
    assert_eq!(h.focus(), Focus::Sessions);
    h.press("1");
    assert_eq!(h.focus(), Focus::Projects);
    h.press("enter");
    assert_eq!(h.focus(), Focus::Sessions);
}

#[test]
fn h_l_and_tab_cycle_only_between_the_lists() {
    let mut h = harness();

    for key in ["l", "l", "h", "h", "tab", "tab", "shift+tab"] {
        let before = h.focus();
        h.press(key);
        let expected = if before == Focus::Projects {
            Focus::Sessions
        } else {
            Focus::Projects
        };
        assert_eq!(h.focus(), expected, "after {key}");
    }
    assert!(h.host.spawned().is_empty());
    assert!(h.app.active.is_none());
}

#[test]
fn only_enter_on_a_session_opens_the_session_pane() {
    let mut h = harness();
    h.press("2 enter");

    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(
        h.app.active.as_ref().map(|s| s.title.as_str()),
        Some("new talk")
    );
}

#[test]
fn normal_mode_q_returns_from_the_session_to_the_last_list() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q");

    assert_eq!(h.focus(), Focus::Sessions);
}

#[test]
fn ctrl_h_leaves_the_session_and_ctrl_l_returns_to_it() {
    let mut h = harness();
    let claude = h.open_new_talk();
    h.press("ctrl+space ctrl+h");
    assert_eq!(h.focus(), Focus::Sessions);

    h.press("ctrl+l");

    assert_eq!(h.focus(), Focus::Session);
    assert!(!h.app.in_normal_mode());
    assert!(h.host.written(claude).is_empty());
}

#[test]
fn slash_filters_projects_as_you_type_and_esc_clears_it() {
    let mut h = harness();

    h.press("/");
    h.type_text("bt");
    assert_eq!(h.project_names(), ["beta"]);
    assert_eq!(h.selected_project(), "beta");
    assert!(h.session_titles().is_empty());

    h.press("esc");
    assert!(h.app.search.is_none());
    assert_eq!(h.project_names(), ["alpha", "beta"]);
}

#[test]
fn enter_keeps_the_search_query_and_returns_keys_to_the_list() {
    let mut h = harness();

    h.press("/");
    h.type_text("alp");
    h.press("enter");
    h.press("j");

    assert!(h.app.search.is_none());
    assert_eq!(h.project_names(), ["alpha"]);
    assert_eq!(h.app.projects.query, "alp");
}

#[test]
fn slash_in_sessions_filters_sessions() {
    let mut h = harness();
    h.press("2 /");
    h.type_text("old");

    assert_eq!(h.session_titles(), ["old talk"]);
    assert_eq!(h.project_names(), ["alpha", "beta"]);
}

#[test]
fn q_quits() {
    let mut h = harness();

    h.press("q");

    assert!(h.app.quit);
}

#[test]
fn question_mark_opens_help_for_the_focused_pane() {
    let mut h = harness();
    h.press("2 ?");

    assert!(matches!(
        h.app.popup,
        Some(crate::popup::Popup::Help {
            context: crate::keymap::Context::Sessions,
            ..
        })
    ));
    h.press("esc");
    assert!(h.app.popup.is_none());
}

#[test]
fn shift_tab_as_terminals_send_it_switches_lists() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut h = harness();

    h.press_raw(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));

    assert_eq!(h.focus(), Focus::Sessions);
}
