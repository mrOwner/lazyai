use domain::ports::InputModes;
use domain::ports::LaunchMode;
use domain::{AgentStatus, SessionId};

use crate::app::Focus;

use super::harness::{Harness, harness};

#[test]
fn enter_on_a_session_resumes_it_and_focuses_the_session_pane() {
    let mut h = harness();

    let process = h.open_new_talk();

    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(
        h.provider.launches()[0].mode,
        LaunchMode::Resume(SessionId::new("s-new"))
    );
    assert_eq!(h.host.spawned()[0].0, process);
    assert_eq!(h.host.spawned()[0].2, h.app.session_size());
    assert!(
        h.app
            .sessions
            .all()
            .iter()
            .any(|e| e.running && e.session.id.as_str() == "s-new")
    );
}

#[test]
fn a_in_sessions_starts_a_new_session_selects_it_and_focuses_it() {
    let mut h = harness();

    h.press("2 a");

    let active = h.app.active.clone().unwrap();
    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(
        h.provider.launches()[0].mode,
        LaunchMode::New(active.id.clone())
    );
    assert_eq!(h.app.sessions.selected().unwrap().session.id, active.id);
    assert_eq!(h.session_titles()[0], "New session");
}

#[test]
fn new_session_without_projects_reports_an_error() {
    let mut h = harness();
    h.press("/");
    h.type_text("zzz");
    h.press("enter 2 a");

    assert!(h.host.spawned().is_empty());
    assert_eq!(h.flash(), "add a project first");
}

#[test]
fn keys_in_the_session_pane_go_to_the_process() {
    let mut h = harness();
    let process = h.open_new_talk();

    h.type_text("hi");
    h.press("enter ctrl+c esc up q j");

    assert_eq!(h.host.written(process), b"hi\r\x03\x1b\x1b[Aqj".to_vec());
    assert_eq!(h.focus(), Focus::Session);
    assert!(!h.app.quit);
}

#[test]
fn arrows_follow_the_application_cursor_mode_of_the_process() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.host.set_modes(InputModes {
        application_cursor: true,
        bracketed_paste: false,
    });

    h.press("up");

    assert_eq!(h.host.written(process), b"\x1bOA".to_vec());
}

#[test]
fn bound_keys_in_the_session_pane_are_not_forwarded() {
    let mut h = harness();
    let process = h.open_new_talk();

    h.press("ctrl+space");

    assert!(h.host.written(process).is_empty());
    assert!(h.app.normal.is_some());
}

#[test]
fn session_pane_without_a_process_falls_back_to_global_keys() {
    let mut h = harness();
    h.press("j 3");
    assert_eq!(h.focus(), Focus::Session);
    assert!(h.host.spawned().is_empty());

    h.press("1");

    assert_eq!(h.focus(), Focus::Projects);
}

#[test]
fn paste_goes_to_the_session_bracketed_when_requested() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.host.set_modes(InputModes {
        application_cursor: false,
        bracketed_paste: true,
    });

    h.paste("a\nb");

    assert_eq!(h.host.written(process), b"\x1b[200~a\nb\x1b[201~".to_vec());
}

#[test]
fn delete_asks_and_removes_the_session_only_on_yes() {
    let mut h = harness();
    h.press("2 d n");
    assert!(h.provider.deleted().is_empty());
    assert_eq!(h.session_titles().len(), 2);

    h.press("d y");

    assert_eq!(h.provider.deleted(), [SessionId::new("s-new")]);
    assert_eq!(h.session_titles(), ["old talk"]);
    assert!(h.app.popup.is_none());
}

#[test]
fn closing_the_active_session_kills_it_but_keeps_the_transcript() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.hook("start", "s-new");
    h.press("ctrl+space q");

    h.press("c");

    assert_eq!(h.host.killed(), [process]);
    assert!(h.provider.deleted().is_empty());
    assert!(h.app.active.is_none());
    assert!(h.app.popup.is_none());
    assert_eq!(h.session_titles().len(), 2);
    assert_eq!(
        h.app.services.status.status(&SessionId::new("s-new")),
        AgentStatus::Idle
    );

    h.press("c");
    assert_eq!(h.host.killed(), [process]);
}

#[test]
fn closing_a_background_session_keeps_the_shown_one() {
    let mut h = harness();
    let background = h.open_new_talk();
    h.press("ctrl+space q j enter");
    let shown = h.active_process();

    h.press("ctrl+space q k c");

    assert_eq!(h.host.killed(), [background]);
    assert_eq!(h.active_process(), shown);
}

#[test]
fn deleting_the_active_session_kills_it_and_clears_the_pane() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q");

    h.press("d y");

    assert_eq!(h.host.killed(), [process]);
    assert!(h.app.active.is_none());
}

#[test]
fn exited_session_is_killed_forgotten_and_focus_returns_to_the_list() {
    let mut h = harness();
    let process = h.open_new_talk();

    h.exited(process);

    assert_eq!(h.host.killed(), [process]);
    assert_eq!(h.focus(), Focus::Sessions);
    assert!(h.app.sessions.all().iter().all(|e| !e.running));
}

#[test]
fn r_types_the_remote_control_toggle_into_the_projects_running_session() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q 1 r");

    assert_eq!(
        h.host.written(process),
        domain::testing::FakeProvider::TOGGLE.to_vec()
    );
}

#[test]
fn r_in_sessions_targets_the_selected_session() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q j r");

    assert!(h.flash().contains("open the session first"));
    assert!(h.host.written(h.active_process()).is_empty());
}

#[test]
fn r_without_a_running_session_reports_an_error_and_writes_nothing() {
    let mut h = harness();

    h.press("r");

    assert_eq!(h.flash(), "no running session to switch remote control for");
}

#[test]
fn attention_filter_in_sessions_keeps_only_sessions_that_need_the_user() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");
    h.hook("stop", "s-new");

    h.press("f");
    assert_eq!(h.session_titles(), ["new talk"]);
    h.press("f");
    assert_eq!(h.session_titles().len(), 3);
}

#[test]
fn active_session_title_follows_the_stored_title() {
    let mut h = harness();
    h.press("2 a");
    let mut stored = h.app.active.clone().unwrap();
    stored.title = "Named by Claude".into();
    h.provider.store(stored);

    h.hook("start", h.app.active.clone().unwrap().id.as_str());

    assert_eq!(h.app.active.as_ref().unwrap().title, "Named by Claude");
}

#[test]
fn focusing_the_session_pane_opens_the_selected_session() {
    let mut h = harness();

    h.press("3");

    assert_eq!(h.app.active.as_ref().unwrap().title, "new talk");
    assert_eq!(h.host.spawned().len(), 1);
}

#[test]
fn r_in_projects_targets_the_selected_projects_session_not_the_active_one() {
    let mut h = harness();
    let alpha_process = h.open_new_talk();
    h.press("ctrl+space q 1 j r");

    assert!(h.host.written(alpha_process).is_empty());
    assert_eq!(h.flash(), "no running session to switch remote control for");
}

#[test]
fn r_refuses_while_claude_is_busy_or_asking() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q 1");

    for event in ["start", "ask"] {
        h.hook(event, "s-new");
        h.press("r");
        assert!(h.host.written(process).is_empty(), "{event}");
        assert!(h.flash().contains("wait"), "{event}: {}", h.flash());
    }
}

#[test]
fn quitting_with_running_sessions_asks_first() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q q");
    assert!(!h.app.quit);

    h.press("n");
    assert!(!h.app.quit);
    assert!(h.host.killed().is_empty());

    h.press("q y");
    assert!(h.app.quit);
    let _ = process;
}

#[test]
fn moving_over_running_sessions_previews_them_without_opening() {
    let mut h = harness();
    let new_talk = h.open_new_talk();
    h.press("ctrl+space q j enter");
    let old_talk = h.active_process();
    h.press("ctrl+space q");

    h.press("k");

    let shown = |h: &Harness| h.app.shown_session().map(|s| s.title.clone());
    assert_eq!(h.app.shown_process(), Some(new_talk));
    assert_eq!(shown(&h).as_deref(), Some("new talk"));
    assert_eq!(h.app.active.as_ref().unwrap().title, "old talk");
    assert_eq!(h.focus(), Focus::Sessions);

    h.press("1");
    assert_eq!(h.app.shown_process(), Some(new_talk));
    h.press("j");
    assert_eq!(h.app.shown_process(), Some(old_talk));
    h.press("k");
    assert_eq!(h.app.shown_process(), Some(new_talk));

    h.press("2 c");
    assert_eq!(shown(&h).as_deref(), Some("old talk"));
    assert_eq!(h.app.shown_process(), Some(old_talk));
    assert!(h.host.written(new_talk).is_empty());
}

#[test]
fn ctrl_l_opens_the_previewed_session() {
    let mut h = harness();
    let new_talk = h.open_new_talk();
    h.press("ctrl+space q j enter");
    h.press("ctrl+space q k");

    h.press("ctrl+l");

    assert_eq!(h.focus(), Focus::Session);
    assert_eq!(h.active_process(), new_talk);
    assert_eq!(h.app.active.as_ref().unwrap().title, "new talk");
}

#[test]
fn ctrl_l_from_the_projects_opens_the_session_they_preview() {
    let mut h = harness();
    let new_talk = h.open_new_talk();
    h.press("ctrl+space q j enter");
    h.press("ctrl+space q k 1");

    h.press("ctrl+l");

    assert_eq!(h.active_process(), new_talk);
    assert_eq!(h.focus(), Focus::Session);
}
