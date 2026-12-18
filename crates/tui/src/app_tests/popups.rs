use std::path::PathBuf;

use crate::popup::Popup;

use super::harness::harness;

fn add_popup_text(h: &super::harness::Harness) -> String {
    match &h.app.popup {
        Some(Popup::AddProject(popup)) => popup.input.text().to_string(),
        other => panic!("expected the add project popup, got {other:?}"),
    }
}

fn add_popup_candidates(h: &super::harness::Harness) -> (Vec<String>, Option<usize>) {
    match &h.app.popup {
        Some(Popup::AddProject(popup)) => (popup.candidates.paths.clone(), popup.selected),
        other => panic!("expected the add project popup, got {other:?}"),
    }
}

#[test]
fn a_offers_recent_directories_that_are_not_projects_yet_first_selected() {
    let mut h = harness();

    h.press("a");

    assert_eq!(add_popup_text(&h), "");
    assert_eq!(
        add_popup_candidates(&h),
        (vec!["/w/gamma".into(), "/code/Delta-API".into()], Some(0))
    );
}

#[test]
fn ctrl_j_and_ctrl_k_pick_a_recent_directory_and_enter_adds_it() {
    let mut h = harness();
    h.press("a ctrl+j ctrl+j ctrl+k");
    assert_eq!(add_popup_candidates(&h).1, Some(1));

    h.press("ctrl+j enter");

    assert!(h.app.popup.is_none());
    assert_eq!(h.project_names(), ["alpha", "beta", "gamma"]);
    assert_eq!(h.selected_project(), "gamma");
}

#[test]
fn typing_searches_recent_directories_by_words() {
    let mut h = harness();
    h.press("a");

    h.type_text("api del");
    assert_eq!(
        add_popup_candidates(&h),
        (vec!["/code/Delta-API".into()], Some(0))
    );
    h.press("enter");

    assert_eq!(h.project_names(), ["alpha", "beta", "Delta-API"]);
}

#[test]
fn tab_on_a_recent_directory_puts_its_path_into_the_field() {
    let mut h = harness();
    h.press("a ctrl+j tab");

    assert_eq!(add_popup_text(&h), "/code/Delta-API");
    assert_eq!(
        add_popup_candidates(&h),
        (
            vec!["/code/Delta-APIa/".into(), "/code/Delta-APIb/".into()],
            None
        )
    );
}

#[test]
fn typed_path_is_added_selected_and_the_popup_closes() {
    let mut h = harness();
    h.press("a");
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
    h.type_text("~/qjky");

    assert_eq!(add_popup_text(&h), "~/qjky");
    assert!(!h.app.quit);
}

#[test]
fn invalid_path_keeps_the_popup_open_with_an_error() {
    let mut h = harness();
    h.press("a");
    h.type_text("~/missing");

    h.press("enter");

    assert_eq!(add_popup_text(&h), "~/missing");
    assert!(h.flash().contains("not a directory"));
    assert_eq!(h.project_names().len(), 2);
}

#[test]
fn tab_completes_the_common_prefix_and_down_picks_a_candidate() {
    let mut h = harness();
    h.press("a");
    h.type_text("~/");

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

    h.paste(" ~/code/x \n");

    assert_eq!(add_popup_text(&h), "~/code/x");
    assert_eq!(
        add_popup_candidates(&h),
        (vec!["~/code/xa/".into(), "~/code/xb/".into()], None)
    );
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
fn f1_shows_help_for_the_session_and_for_normal_mode() {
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
            context: crate::keymap::Context::Normal,
            ..
        })
    ));
    assert!(h.host.written(claude).is_empty());
}
