use domain::{AgentStatus, SessionId};

use crate::app::Focus;
use ratatui::crossterm::event::Event;

use super::harness::harness;

fn status(h: &super::harness::Harness, id: &str) -> AgentStatus {
    h.app.services.status.status(&SessionId::new(id))
}

#[test]
fn hook_status_shows_on_the_project_and_the_session() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q");

    h.hook("start", "s-new");

    let alpha = h.app.projects.all()[0].clone();
    assert_eq!(h.app.project_status(&alpha), AgentStatus::InProgress);
    let entry = h.app.sessions.selected().unwrap().session.clone();
    assert_eq!(h.app.session_status(&entry), AgentStatus::InProgress);
}

#[test]
fn finished_session_out_of_sight_notifies_with_project_and_title() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a");

    h.hook("stop", "s-new");

    assert_eq!(
        h.notifier.sent(),
        [(
            "lazyai · alpha".to_string(),
            "new talk — finished".to_string()
        )]
    );
    assert_eq!(status(&h, "s-new"), AgentStatus::Done);
}

#[test]
fn question_out_of_sight_notifies_as_needing_input() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a");

    h.hook("ask", "s-new");

    assert_eq!(h.notifier.sent()[0].1, "new talk — needs your input");
}

#[test]
fn finished_session_on_screen_is_acknowledged_without_a_notification() {
    let mut h = harness();
    h.open_new_talk();

    h.hook("stop", "s-new");

    assert!(h.notifier.sent().is_empty());
    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}

#[test]
fn unfocused_app_notifies_even_for_the_session_on_screen_and_keeps_it_done() {
    let mut h = harness();
    h.open_new_talk();
    h.event(Event::FocusLost);

    h.hook("stop", "s-new");

    assert_eq!(h.notifier.sent().len(), 1);
    assert_eq!(status(&h, "s-new"), AgentStatus::Done);
}

#[test]
fn opening_a_done_session_acknowledges_it() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");
    h.hook("stop", "s-new");
    assert_eq!(status(&h, "s-new"), AgentStatus::Done);

    h.press("j enter");

    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}

#[test]
fn attention_filter_keeps_projects_with_done_or_questions_and_toggles_off() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q 1");

    h.press("f");
    assert!(h.project_names().is_empty());

    h.hook("ask", "s-new");
    assert_eq!(h.project_names(), ["alpha"]);
    h.hook("start", "s-new");
    assert!(h.project_names().is_empty());
    h.hook("stop", "s-new");
    assert_eq!(h.project_names(), ["alpha"]);

    h.press("f");
    assert_eq!(h.project_names(), ["alpha", "beta"]);
}

#[test]
fn stopped_session_is_idle_whatever_its_last_hook_said() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q");
    h.hook("start", "s-new");

    h.exited(process);

    let alpha = h.app.projects.all()[0].clone();
    assert_eq!(h.app.project_status(&alpha), AgentStatus::Idle);
}

#[test]
fn attention_filter_keeps_a_project_with_one_done_and_one_busy_session() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a");
    let busy = h.app.active.clone().unwrap().id;
    h.press("ctrl+space q 1");

    h.hook("stop", "s-new");
    h.hook("start", busy.as_str());
    h.press("f");

    assert_eq!(h.project_names(), ["alpha"]);
}

#[test]
fn session_hidden_by_an_embedded_editor_is_not_visible() {
    let mut h = super::harness::harness_with_editors(super::harness::embedded_editor());
    h.open_new_talk();
    h.press("ctrl+space q 1 e");
    assert!(h.app.embedded.is_some());

    h.hook("stop", "s-new");

    assert_eq!(h.notifier.sent().len(), 1);
    assert_eq!(status(&h, "s-new"), AgentStatus::Done);
}

#[test]
fn active_session_on_screen_counts_as_seen_whatever_pane_has_focus() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q");

    h.hook("stop", "s-new");

    assert!(h.notifier.sent().is_empty());
    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}

#[test]
fn returning_to_the_app_acknowledges_the_session_on_screen() {
    let mut h = harness();
    h.open_new_talk();
    h.event(Event::FocusLost);
    h.hook("stop", "s-new");

    h.event(Event::FocusGained);

    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}

#[test]
fn transcript_switch_keeps_one_running_session_with_its_status() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");
    let mut cleared = h
        .app
        .sessions
        .all()
        .iter()
        .find(|e| e.session.id.as_str() == "s-new")
        .unwrap()
        .session
        .clone();
    cleared.id = SessionId::new("after-clear");
    cleared.title = "after clear".into();
    h.provider.store(cleared);

    h.hook_reporting("ask", "s-new", "after-clear");
    let running: Vec<_> = h
        .app
        .sessions
        .all()
        .iter()
        .filter(|e| e.running)
        .map(|e| e.session.id.to_string())
        .collect();
    assert!(!running.contains(&"s-new".to_string()), "{running:?}");

    let entry = h
        .app
        .sessions
        .all()
        .iter()
        .find(|e| e.session.id.as_str() == "after-clear")
        .unwrap()
        .clone();
    assert!(entry.running);
    assert_eq!(
        h.app.session_status(&entry.session),
        AgentStatus::NeedsInput
    );
    h.app
        .sessions
        .select_where(|e| e.session.id.as_str() == "after-clear");
    h.press("enter");
    assert_eq!(h.active_process(), process);
    assert_eq!(h.host.spawned().len(), 2);
}

#[test]
fn active_session_follows_a_transcript_switch() {
    let mut h = harness();
    let process = h.open_new_talk();

    h.hook_reporting("start", "s-new", "after-clear");
    h.hook_reporting("stop", "s-new", "after-clear");

    assert_eq!(h.app.active.as_ref().unwrap().id.as_str(), "after-clear");
    assert_eq!(h.active_process(), process);
    assert!(h.notifier.sent().is_empty());
}

#[test]
fn switched_session_exit_and_focus_still_work() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");
    h.press("j enter");
    h.hook_reporting("stop", "s-new", "after-clear");
    h.press("ctrl+space");

    h.exited(process);

    assert!(h.app.normal.is_none());
    assert_eq!(h.focus(), Focus::Sessions);
}

#[test]
fn hooks_arriving_after_the_session_exited_are_ignored() {
    let mut h = harness();
    let process = h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");

    h.exited(process);
    h.hook("stop", "s-new");
    h.hook("start", "s-new");

    assert!(h.notifier.sent().is_empty());
    h.press("j enter");
    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}

#[test]
fn deleting_a_switched_session_forgets_the_status_of_its_origin() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q");
    h.hook_reporting("ask", "s-new", "after-clear");
    let mut cleared = h
        .app
        .sessions
        .all()
        .iter()
        .find(|e| e.session.id.as_str() == "s-new")
        .unwrap()
        .session
        .clone();
    cleared.id = SessionId::new("after-clear");
    h.provider.store(cleared);
    h.app.reload_sessions();
    h.app
        .sessions
        .select_where(|e| e.session.id.as_str() == "after-clear");

    h.press("d y");

    assert_eq!(status(&h, "s-new"), AgentStatus::Idle);
}
