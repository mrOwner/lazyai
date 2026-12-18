use super::harness::harness;

#[test]
fn layout_is_english_for_commands_and_restored_while_typing_to_the_ai() {
    let mut h = harness();
    h.press("j");
    assert_eq!(h.layout.selected(), ["en"]);

    h.press("k");
    h.open_new_talk();
    assert_eq!(h.layout.selected(), ["en", "ru"]);

    h.press("ctrl+space");
    assert_eq!(h.layout.selected(), ["en", "ru", "en"]);
    h.press("i");
    assert_eq!(h.layout.selected(), ["en", "ru", "en", "ru"]);

    h.press("ctrl+/");
    assert_eq!(h.layout.selected(), ["en", "ru", "en", "ru", "en"]);
}

#[test]
fn layout_switched_while_typing_is_the_one_restored() {
    let mut h = harness();
    h.open_new_talk();
    h.layout.switch_to("uk");

    h.press("ctrl+space i");

    assert_eq!(h.layout.selected().last().map(String::as_str), Some("uk"));
}

#[test]
fn text_of_a_jump_or_search_is_typed_in_your_layout_and_labels_follow_it() {
    let mut h = harness();
    h.host.set_history(&["привет мир", "прыжок тут", "❯ "]);
    h.open_new_talk();
    h.press("ctrl+space");
    assert_eq!(h.layout.selected(), ["en", "ru", "en"]);

    h.press("s");
    assert_eq!(h.layout.selected(), ["en", "ru", "en", "ru"]);
    h.type_text("пр");
    let picker = h.app.normal.as_ref().unwrap().jump.as_ref().unwrap();
    let labels: Vec<_> = picker
        .targets
        .iter()
        .map(|t| t.label.map(|l| picker.label_layout().localize(l)))
        .collect();
    assert_eq!(labels, [Some('ф'), Some('в')]);

    h.press("в");
    assert_eq!(
        h.app.normal.as_ref().unwrap().machine.cursor(),
        crate::normal_mode::Pos::new(0, 0)
    );
    assert_eq!(h.layout.selected(), ["en", "ru", "en", "ru", "en"]);

    h.press("/");
    assert_eq!(h.layout.selected().last().map(String::as_str), Some("ru"));
    h.press("esc");
    assert_eq!(h.layout.selected().last().map(String::as_str), Some("en"));
}
