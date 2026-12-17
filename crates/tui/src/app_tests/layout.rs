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
