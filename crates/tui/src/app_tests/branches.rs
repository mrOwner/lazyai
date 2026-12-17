use domain::ProjectId;

use super::harness::{ALPHA, BETA, harness};
use crate::event::UiEvent;

#[test]
fn branches_are_read_for_every_project_and_follow_checkouts() {
    let mut h = harness();
    assert_eq!(
        h.app
            .branches
            .get(&ProjectId::new(ALPHA))
            .map(String::as_str),
        Some("main")
    );
    assert_eq!(h.app.branches.get(&ProjectId::new(BETA)), None);

    h.branches.set(ALPHA, "feature/x");
    h.branches.set(BETA, "dev");
    for _ in 0..15 {
        h.app.handle(UiEvent::Tick);
    }
    assert_eq!(
        h.app
            .branches
            .get(&ProjectId::new(ALPHA))
            .map(String::as_str),
        Some("main")
    );
    h.app.handle(UiEvent::Tick);

    assert_eq!(
        h.app
            .branches
            .get(&ProjectId::new(ALPHA))
            .map(String::as_str),
        Some("feature/x")
    );
    assert_eq!(
        h.app
            .branches
            .get(&ProjectId::new(BETA))
            .map(String::as_str),
        Some("dev")
    );
}
