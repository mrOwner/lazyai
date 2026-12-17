use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::ports::{HookBridge, LaunchMode};
use domain::testing::{FakeHost, FakeProvider};
use domain::{AgentStatus, DomainError, HookMessage, Project, ProviderId, SessionId, TermSize};

use super::*;

const SIZE: TermSize = TermSize {
    rows: 30,
    cols: 100,
};

fn project(path: &str) -> Project {
    Project::from_path(PathBuf::from(path))
}

fn bridge() -> HookBridge {
    HookBridge {
        program: PathBuf::from("/bin/lazyai"),
        socket: PathBuf::from("/tmp/hook.sock"),
    }
}

struct Fixture {
    host: Arc<FakeHost>,
    alpha: Arc<FakeProvider>,
    beta: Arc<FakeProvider>,
    service: SessionService,
}

fn fixture_with(alpha: FakeProvider, remote_control_on_create: bool) -> Fixture {
    let host = Arc::new(FakeHost::default());
    let alpha = Arc::new(alpha);
    let beta = Arc::new(FakeProvider::new("beta").with_session(
        "b1",
        Path::new("/w/app"),
        "beta session",
        50,
    ));
    let mut registry = ProviderRegistry::default();
    registry.register(alpha.clone());
    registry.register(beta.clone());
    let service = SessionService::new(
        registry,
        host.clone(),
        Some(bridge()),
        remote_control_on_create,
    );
    Fixture {
        host,
        alpha,
        beta,
        service,
    }
}

fn fixture() -> Fixture {
    fixture_with(
        FakeProvider::new("alpha")
            .with_session("a-old", Path::new("/w/app"), "old", 100)
            .with_session("a-new", Path::new("/w/app"), "new", 10)
            .with_session("other", Path::new("/w/other"), "elsewhere", 1),
        false,
    )
}

fn ids(entries: &[SessionEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.session.id.as_str()).collect()
}

#[test]
fn list_merges_providers_for_the_project_newest_first() {
    let f = fixture();

    let entries = f.service.list(&project("/w/app")).unwrap();

    assert_eq!(ids(&entries), ["a-new", "b1", "a-old"]);
    assert!(entries.iter().all(|e| !e.running));
}

#[test]
fn list_shows_a_new_unsaved_session_only_in_its_project_and_once() {
    let mut f = fixture();
    let (created, _) = f.service.create(&project("/w/app"), SIZE).unwrap();

    let app = f.service.list(&project("/w/app")).unwrap();
    let other = f.service.list(&project("/w/other")).unwrap();

    assert_eq!(ids(&app)[0], created.id.as_str());
    assert!(app[0].running);
    assert_eq!(app.len(), 4);
    assert_eq!(ids(&other), ["other"]);

    f.alpha.store(created.clone());
    let saved = f.service.list(&project("/w/app")).unwrap();
    assert_eq!(
        saved.iter().filter(|e| e.session.id == created.id).count(),
        1
    );
}

#[test]
fn list_marks_resumed_stored_sessions_as_running() {
    let mut f = fixture();
    let stored = f.service.list(&project("/w/app")).unwrap()[2]
        .session
        .clone();

    f.service.open(&stored, SIZE).unwrap();

    let entries = f.service.list(&project("/w/app")).unwrap();
    let running: Vec<_> = entries
        .iter()
        .filter(|e| e.running)
        .map(|e| e.session.id.as_str())
        .collect();
    assert_eq!(running, ["a-old"]);
}

#[test]
fn create_launches_a_new_session_of_the_default_provider_with_hooks_and_origin() {
    let mut f = fixture();

    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    assert_eq!(session.provider, ProviderId::new("alpha"));
    assert_eq!(session.project_path, PathBuf::from("/w/app"));
    let launches = f.alpha.launches();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].mode, LaunchMode::New(session.id.clone()));
    assert!(!launches[0].remote_control);
    assert_eq!(launches[0].hook_bridge, Some(bridge()));
    let (spawned, spec, size) = f.host.spawned().remove(0);
    assert_eq!(spawned, process);
    assert_eq!(size, SIZE);
    assert_eq!(
        spec.env.get(HookMessage::ORIGIN_ENV),
        Some(&session.id.to_string())
    );
    assert_eq!(f.service.process(&session), Some(process));
    assert!(f.beta.launches().is_empty());
}

#[test]
fn create_enables_remote_control_when_configured() {
    let mut f = fixture_with(FakeProvider::new("alpha"), true);

    f.service.create(&project("/w/app"), SIZE).unwrap();

    assert!(f.alpha.launches()[0].remote_control);
}

#[test]
fn open_resumes_a_stopped_session_without_remote_control() {
    let mut f = fixture_with(FakeProvider::new("alpha"), true);
    let stored = f
        .service
        .list(&project("/w/app"))
        .unwrap()
        .remove(0)
        .session;

    let process = f.service.open(&stored, SIZE).unwrap();

    let launch = f.beta.launches().remove(0);
    assert_eq!(launch.mode, LaunchMode::Resume(SessionId::new("b1")));
    assert!(!launch.remote_control);
    assert_eq!(f.service.process(&stored), Some(process));
}

#[test]
fn open_reuses_the_running_process() {
    let mut f = fixture();
    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    assert_eq!(f.service.open(&session, SIZE).unwrap(), process);
    assert_eq!(f.host.spawned().len(), 1);
}

#[test]
fn same_id_of_another_provider_is_a_different_session() {
    let mut f = fixture();
    let alpha_session = f.service.list(&project("/w/app")).unwrap()[0]
        .session
        .clone();
    let mut beta_twin = alpha_session.clone();
    beta_twin.provider = ProviderId::new("beta");

    f.service.open(&alpha_session, SIZE).unwrap();

    assert_eq!(f.service.process(&beta_twin), None);
}

#[test]
fn delete_kills_a_running_session_and_removes_it_from_the_provider() {
    let mut f = fixture();
    let session = f.service.list(&project("/w/app")).unwrap()[0]
        .session
        .clone();
    let process = f.service.open(&session, SIZE).unwrap();

    f.service.delete(&session).unwrap();

    assert_eq!(f.host.killed(), [process]);
    assert_eq!(f.alpha.deleted(), std::slice::from_ref(&session.id));
    assert_eq!(f.service.process(&session), None);
    assert!(f.service.running().next().is_none());
}

#[test]
fn close_kills_a_running_session_but_keeps_it_listed() {
    let mut f = fixture();
    let session = f.service.list(&project("/w/app")).unwrap()[0]
        .session
        .clone();
    let process = f.service.open(&session, SIZE).unwrap();

    assert!(f.service.close(&session).unwrap());

    assert_eq!(f.host.killed(), [process]);
    assert!(f.alpha.deleted().is_empty());
    assert_eq!(f.service.process(&session), None);
    let listed = f.service.list(&project("/w/app")).unwrap();
    assert_eq!(listed[0].session.id, session.id);
    assert!(!listed[0].running);
    assert!(!f.service.close(&session).unwrap());
    assert_eq!(f.host.killed(), [process]);
}

#[test]
fn delete_of_a_stopped_session_kills_nothing() {
    let mut f = fixture();
    let session = f.service.list(&project("/w/app")).unwrap()[0]
        .session
        .clone();

    f.service.delete(&session).unwrap();

    assert!(f.host.killed().is_empty());
    assert_eq!(f.alpha.deleted(), [session.id]);
}

#[test]
fn toggle_remote_control_types_the_provider_command_into_the_session() {
    let mut f = fixture();
    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    f.service
        .toggle_remote_control(&session, AgentStatus::Idle)
        .unwrap();

    assert_eq!(f.host.written(process), FakeProvider::TOGGLE);
}

#[test]
fn toggle_remote_control_needs_a_running_session() {
    let f = fixture();
    let stored = f.service.list(&project("/w/app")).unwrap()[0]
        .session
        .clone();

    assert!(
        f.service
            .toggle_remote_control(&stored, AgentStatus::Idle)
            .is_err()
    );
}

#[test]
fn toggle_remote_control_is_unsupported_without_the_capability() {
    let mut f = fixture_with(FakeProvider::new("alpha").without_remote_control(), false);
    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    let error = f
        .service
        .toggle_remote_control(&session, AgentStatus::Done)
        .unwrap_err();

    assert!(matches!(error, DomainError::Unsupported(..)));
    assert!(f.host.written(process).is_empty());
}

#[test]
fn forget_releases_only_the_exited_process() {
    let mut f = fixture();
    let (first, first_process) = f.service.create(&project("/w/app"), SIZE).unwrap();
    let (second, second_process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    assert_eq!(f.service.forget(first_process), Some(first.clone()));
    assert_eq!(f.service.forget(first_process), None);

    assert_eq!(f.service.process(&first), None);
    assert_eq!(f.service.process(&second), Some(second_process));
    assert_eq!(f.service.session_of(second_process), Some(&second));
    assert_eq!(f.service.running_session(&second.id), Some(&second));
    assert_eq!(f.service.running_session(&first.id), None);
}

#[test]
fn toggle_remote_control_refuses_while_the_session_works_or_asks() {
    let mut f = fixture();
    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();

    for status in [AgentStatus::InProgress, AgentStatus::NeedsInput] {
        assert!(f.service.toggle_remote_control(&session, status).is_err());
    }
    assert!(f.host.written(process).is_empty());
    f.service
        .toggle_remote_control(&session, AgentStatus::Done)
        .unwrap();
    assert_eq!(f.host.written(process), FakeProvider::TOGGLE);
}

#[test]
fn a_running_session_that_switched_transcripts_stays_one_running_entry() {
    let mut f = fixture();
    let (session, process) = f.service.create(&project("/w/app"), SIZE).unwrap();
    let cleared = SessionId::new("after-clear");
    f.alpha.store(Session {
        id: cleared.clone(),
        ..session.clone()
    });

    f.service.follow(&session.id, cleared.clone());

    let entries = f.service.list(&project("/w/app")).unwrap();
    let running: Vec<_> = entries
        .iter()
        .filter(|e| e.running)
        .map(|e| e.session.id.as_str())
        .collect();
    assert_eq!(running, ["after-clear"]);
    assert_eq!(entries.len(), 4);
    assert_eq!(f.service.process(&session), None);
    let stored = entries
        .iter()
        .find(|e| e.session.id == cleared)
        .unwrap()
        .session
        .clone();
    assert_eq!(f.service.open(&stored, SIZE).unwrap(), process);
    assert_eq!(f.host.spawned().len(), 1);
    assert_eq!(f.service.origin(&stored), Some(&session.id));
}

#[test]
fn follow_of_an_unknown_session_changes_nothing() {
    let mut f = fixture();
    let (session, _) = f.service.create(&project("/w/app"), SIZE).unwrap();

    f.service
        .follow(&SessionId::new("nope"), SessionId::new("x"));

    assert_eq!(f.service.origin(&session), Some(&session.id));
}

#[test]
fn unsaved_switched_session_is_listed_under_its_current_id() {
    let mut f = fixture();
    let (session, _) = f.service.create(&project("/w/app"), SIZE).unwrap();

    f.service.follow(&session.id, SessionId::new("after-clear"));

    let entries = f.service.list(&project("/w/app")).unwrap();
    assert_eq!(entries[0].session.id, SessionId::new("after-clear"));
    assert!(entries[0].running);
    assert!(!entries.iter().any(|e| e.session.id == session.id));
}
