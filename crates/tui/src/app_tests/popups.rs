use std::path::PathBuf;

use crate::popup::Popup;

use super::harness::harness;

fn add_popup_text(h: &super::harness::Harness) -> String {
    match &h.app.popup {
        Some(Popup::AddProject { input, .. }) => input.text().to_string(),
        other => panic!("expected the add project popup, got {other:?}"),
    }
}

#[test]
fn a_opens_the_add_popup_prefilled_with_home() {
    let mut h = harness();

    h.press("a");

    assert_eq!(add_popup_text(&h), "~/");
}

#[test]
fn typed_path_is_added_selected_and_the_popup_closes() {
    let mut h = harness();
    h.press("a");
    h.press("ctrl+u");
    h.type_text("/w/gamma");

    h.press("enter");

    assert!(h.app.popup.is_none());
    assert_eq!(h.project_names(), ["alpha", "beta", "gamma"]);
    assert_eq!(h.selected_project(), "gamma");
    assert_eq!(h.flash(), "added gamma");
}

#[test]
fn letters_bound_elsewhere_are_typed_into_the_path() {
    let mut h = harness();
    h.press("a");
    h.type_text("qjky");

    assert_eq!(add_popup_text(&h), "~/qjky");
    assert!(!h.app.quit);
}

#[test]
fn invalid_path_keeps_the_popup_open_with_an_error() {
    let mut h = harness();
    h.press("a");
    h.type_text("missing");

    h.press("enter");

    assert_eq!(add_popup_text(&h), "~/missing");
    assert!(h.flash().contains("not a directory"));
    assert_eq!(h.project_names().len(), 2);
}

#[test]
fn tab_completes_the_common_prefix_and_down_picks_a_candidate() {
    let mut h = harness();
    h.press("a");

    h.press("tab");
    assert_eq!(add_popup_text(&h), "~/");

    h.press("down enter");
    assert_eq!(add_popup_text(&h), "~/a/");
    assert!(h.app.popup.is_some());

    h.press("down down tab");
    assert_eq!(add_popup_text(&h), "~/a/b/");
}

#[test]
fn paste_into_the_add_popup_appends_trimmed_text() {
    let mut h = harness();
    h.press("a");

    h.paste(" code/x \n");

    assert_eq!(add_popup_text(&h), "~/code/x");
}

#[test]
fn esc_closes_the_add_popup_without_adding() {
    let mut h = harness();
    h.press("a");
    h.type_text("x");

    h.press("esc");

    assert!(h.app.popup.is_none());
    assert_eq!(h.project_names().len(), 2);
}

#[test]
fn d_removes_the_project_only_after_yes() {
    let mut h = harness();
    h.press("d esc");
    assert_eq!(h.project_names().len(), 2);

    h.press("d y");

    assert_eq!(h.project_names(), ["beta"]);
    assert_eq!(h.selected_project(), "beta");
    assert!(h.session_titles().is_empty());
}

#[test]
fn e_with_several_editors_asks_and_opens_the_chosen_one() {
    let mut h = harness();
    h.press("e");
    assert!(
        matches!(&h.app.popup, Some(Popup::ChooseEditor { names, .. }) if names == &["nvim", "vscode"])
    );

    h.press("down enter");

    assert_eq!(
        h.editors.launched(),
        [("vscode".to_string(), PathBuf::from("/w/alpha"))]
    );
    assert!(h.app.popup.is_none());
}

#[test]
fn o_and_shift_o_open_the_selected_projects_repository_and_merge_request() {
    let mut h = harness();

    h.press("j o O");

    assert_eq!(h.browser.opened(), ["repo:/w/beta", "mr:/w/beta"]);
}

#[test]
fn f1_shows_help_for_the_session_and_for_copy_mode() {
    let mut h = harness();
    let claude = h.open_new_talk();

    h.press("f1");
    assert!(matches!(
        h.app.popup,
        Some(crate::popup::Popup::Help {
            context: crate::keymap::Context::Session,
            ..
        })
    ));
    h.press("esc ctrl+space f1");
    assert!(matches!(
        h.app.popup,
        Some(crate::popup::Popup::Help {
            context: crate::keymap::Context::Copy,
            ..
        })
    ));
    assert!(h.host.written(claude).is_empty());
}
