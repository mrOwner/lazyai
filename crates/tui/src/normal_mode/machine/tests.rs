use super::*;

fn mode_at(lines: &[&str], cursor: Pos) -> NormalMode {
    let mut mode = NormalMode::new(Grid::from_lines(lines), 10);
    mode.set_cursor(cursor);
    mode
}

fn feed_all(mode: &mut NormalMode, tokens: &[Token]) -> Effect {
    tokens.iter().fold(Effect::None, |_, &t| mode.feed(t))
}

#[test]
fn starts_on_the_last_non_blank_row_with_it_in_view() {
    let mode = NormalMode::new(Grid::from_lines(&["a", "  b", "", ""]), 2);
    assert_eq!(mode.cursor(), Pos::new(1, 2));
    assert_eq!(mode.viewport(), Viewport { top: 0, height: 2 });
}

#[test]
fn scrolling_keeps_the_cursor_in_view_and_stops_at_the_last_text() {
    let lines = ["0", "1", "2", "3", "  4", "5", "", ""];
    let mut mode = NormalMode::new(Grid::from_lines(&lines), 3);
    assert_eq!(mode.viewport().top, 3);
    assert!(mode.at_bottom());

    mode.scroll(-2);
    assert_eq!(mode.viewport().top, 1);
    assert_eq!(mode.cursor(), Pos::new(3, 0));
    assert!(!mode.at_bottom());

    mode.scroll(-5);
    assert_eq!(mode.viewport().top, 0);
    assert_eq!(mode.cursor(), Pos::new(2, 0));

    mode.scroll(1);
    assert_eq!(mode.viewport().top, 1);
    assert_eq!(mode.cursor(), Pos::new(2, 0));

    mode.scroll(10);
    assert_eq!(mode.viewport().top, 3);
    assert_eq!(mode.cursor(), Pos::new(3, 0));
    assert!(mode.at_bottom());
}

#[test]
fn yiq_yanks_inside_quotes_and_returns_to_normal() {
    let mut mode = mode_at(&["say \"hello world\" now"], Pos::new(0, 0));
    assert!(!mode.awaiting_object());
    mode.feed(Token::Yank);
    assert!(mode.awaiting_object());
    mode.feed(Token::Inner);
    assert!(mode.awaiting_object_kind());
    let effect = mode.feed(Token::Object(ObjectKind::AnyQuote));
    assert_eq!(effect, Effect::Yank("hello world".into()));
    assert_eq!(mode.cursor(), Pos::new(0, 5));
    assert!(!mode.awaiting_object() && !mode.awaiting_object_kind());
}

#[test]
fn quote_operator_returns_the_text_for_quoting() {
    let mut mode = mode_at(&["one two"], Pos::new(0, 0));
    let effect = feed_all(
        &mut mode,
        &[Token::Quote, Token::Inner, Token::Object(ObjectKind::Word)],
    );
    assert_eq!(effect, Effect::Quote("one".into()));
    let effect = feed_all(&mut mode, &[Token::Quote, Token::Quote]);
    assert_eq!(effect, Effect::Quote("one two\n".into()));
}

#[test]
fn counted_yank_line_takes_that_many_lines() {
    let mut mode = mode_at(&["a", "b", "c", "d"], Pos::new(1, 0));
    let effect = feed_all(&mut mode, &[Token::Count(2), Token::YankLine]);
    assert_eq!(effect, Effect::Yank("b\nc\n".into()));
    let effect = feed_all(&mut mode, &[Token::Count(9), Token::Yank, Token::Yank]);
    assert_eq!(effect, Effect::Yank("b\nc\nd\n".into()));
}

#[test]
fn yank_with_motion_is_exclusive_for_w_and_inclusive_for_dollar() {
    let mut mode = mode_at(&["alpha beta gamma"], Pos::new(0, 6));
    assert_eq!(
        feed_all(
            &mut mode,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("beta".into())
    );
    assert_eq!(
        feed_all(&mut mode, &[Token::Yank, Token::Motion(Motion::LineEnd)]),
        Effect::Yank("beta gamma".into())
    );
    assert_eq!(
        feed_all(
            &mut mode,
            &[
                Token::Yank,
                Token::Count(2),
                Token::Motion(Motion::WordForward)
            ]
        ),
        Effect::Yank("beta gamma".into())
    );
}

#[test]
fn yank_down_is_linewise() {
    let mut mode = mode_at(&["one", "two", "three"], Pos::new(0, 1));
    let effect = feed_all(&mut mode, &[Token::Yank, Token::Motion(Motion::Down)]);
    assert_eq!(effect, Effect::Yank("one\ntwo\n".into()));
    assert_eq!(mode.cursor(), Pos::new(0, 1));
}

#[test]
fn counts_repeat_motions_and_zero_alone_goes_to_line_start() {
    let mut mode = mode_at(&["a b c d"], Pos::new(0, 4));
    mode.feed(Token::Count(0));
    assert_eq!(mode.cursor(), Pos::new(0, 0));
    feed_all(
        &mut mode,
        &[Token::Count(3), Token::Motion(Motion::WordForward)],
    );
    assert_eq!(mode.cursor(), Pos::new(0, 6));
}

#[test]
fn visual_selection_extends_with_motions_and_yanks() {
    let mut mode = mode_at(&["hello world"], Pos::new(0, 0));
    mode.feed(Token::VisualChar);
    mode.feed(Token::Motion(Motion::WordEnd));
    assert_eq!(mode.status_line(), "-- VISUAL --");
    assert_eq!(
        mode.selection(),
        Some(Selection::new(
            Pos::new(0, 0),
            Pos::new(0, 4),
            SelectionKind::Char
        ))
    );
    assert_eq!(mode.feed(Token::Yank), Effect::Yank("hello".into()));
    assert_eq!(mode.selection(), None);
}

#[test]
fn visual_text_object_replaces_the_selection() {
    let mut mode = mode_at(&["f(a, b)"], Pos::new(0, 2));
    feed_all(
        &mut mode,
        &[
            Token::VisualChar,
            Token::Around,
            Token::Object(ObjectKind::Paren),
        ],
    );
    assert_eq!(mode.feed(Token::Quote), Effect::Quote("(a, b)".into()));
}

#[test]
fn cancel_clears_pending_and_visual_but_exits_from_normal() {
    let mut mode = mode_at(&["x"], Pos::new(0, 0));
    mode.feed(Token::Yank);
    assert_eq!(mode.feed(Token::Cancel), Effect::None);
    mode.feed(Token::VisualLine);
    assert_eq!(mode.feed(Token::Cancel), Effect::None);
    assert_eq!(mode.selection(), None);
    assert_eq!(mode.feed(Token::Cancel), Effect::ExitToInsert);
}

#[test]
fn search_jumps_and_n_repeats_with_wraparound() {
    let mut mode = mode_at(&["foo", "bar foo", "foo"], Pos::new(0, 0));
    assert_eq!(
        mode.feed(Token::SearchForward),
        Effect::StartSearch {
            direction: Direction::Forward
        }
    );
    assert!(mode.set_search(Search::new("foo", Direction::Forward)));
    assert_eq!(mode.cursor(), Pos::new(1, 4));
    mode.feed(Token::NextMatch);
    assert_eq!(mode.cursor(), Pos::new(2, 0));
    mode.feed(Token::NextMatch);
    assert_eq!(mode.cursor(), Pos::new(0, 0));
    mode.feed(Token::PrevMatch);
    assert_eq!(mode.cursor(), Pos::new(2, 0));
    assert!(!mode.set_search(Search::new("zzz", Direction::Forward)));
}

#[test]
fn status_line_shows_pending_operator_and_count() {
    let mut mode = mode_at(&["x"], Pos::new(0, 0));
    feed_all(&mut mode, &[Token::Count(3), Token::Yank, Token::Inner]);
    assert_eq!(mode.status_line(), "3yi");
}

#[test]
fn huge_counts_are_capped_instead_of_hanging_or_overflowing() {
    let grid = Grid::from_lines(&["one two", "three", "four"]);
    let mut machine = NormalMode::new(grid, 3);
    machine.feed(Token::Motion(Motion::Top));
    for _ in 0..25 {
        machine.feed(Token::Count(9));
    }
    machine.feed(Token::Motion(Motion::WordForward));
    assert_eq!(machine.cursor().row, 2);

    machine.feed(Token::Motion(Motion::Top));
    for _ in 0..25 {
        machine.feed(Token::Count(9));
    }
    let effect = machine.feed(Token::YankLine);
    assert_eq!(effect, Effect::Yank("one two\nthree\nfour\n".into()));
}

#[test]
fn exclusive_motions_end_before_the_target_even_across_lines() {
    let lines = ["foo bar", "baz"];
    let mut at_bar = mode_at(&lines, Pos::new(0, 4));
    assert_eq!(
        feed_all(
            &mut at_bar,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("bar".into())
    );

    let mut at_start = mode_at(&lines, Pos::new(0, 0));
    assert_eq!(
        feed_all(
            &mut at_start,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("foo".into())
    );

    let mut backwards = mode_at(&lines, Pos::new(0, 4));
    assert_eq!(
        feed_all(
            &mut backwards,
            &[Token::Yank, Token::Motion(Motion::WordBackward)]
        ),
        Effect::Yank("foo".into())
    );

    let mut inclusive = mode_at(&lines, Pos::new(0, 0));
    assert_eq!(
        feed_all(
            &mut inclusive,
            &[Token::Yank, Token::Motion(Motion::WordEnd)]
        ),
        Effect::Yank("foo".into())
    );

    let mut last = mode_at(&lines, Pos::new(1, 0));
    assert_eq!(
        feed_all(
            &mut last,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("baz".into())
    );

    let mut into_indented = mode_at(&["foo", "  bar"], Pos::new(0, 0));
    assert_eq!(
        feed_all(
            &mut into_indented,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("foo".into())
    );

    let mut past_indentation = mode_at(&["foo", "  bar baz"], Pos::new(0, 0));
    assert_eq!(
        feed_all(
            &mut past_indentation,
            &[
                Token::Yank,
                Token::Count(2),
                Token::Motion(Motion::WordForward)
            ]
        ),
        Effect::Yank("foo\n  bar".into())
    );
}

#[test]
fn doubling_an_operator_takes_lines_but_mixing_does_not() {
    let lines = ["one", "two"];
    let mut quote = mode_at(&lines, Pos::new(0, 0));
    assert_eq!(
        feed_all(&mut quote, &[Token::Quote, Token::Quote]),
        Effect::Quote("one\n".into())
    );

    let mut mixed = mode_at(&lines, Pos::new(0, 0));
    let effect = feed_all(&mut mixed, &[Token::Yank, Token::Quote]);
    assert!(
        !matches!(effect, Effect::Yank(_) | Effect::Quote(_)),
        "{effect:?}"
    );
    let mut mixed = mode_at(&lines, Pos::new(0, 0));
    let effect = feed_all(&mut mixed, &[Token::Quote, Token::Yank]);
    assert!(
        !matches!(effect, Effect::Yank(_) | Effect::Quote(_)),
        "{effect:?}"
    );
}

#[test]
fn around_object_through_the_operator() {
    let mut mode = mode_at(&["foo bar"], Pos::new(0, 1));
    assert_eq!(
        feed_all(
            &mut mode,
            &[Token::Yank, Token::Around, Token::Object(ObjectKind::Word)]
        ),
        Effect::Yank("foo".into())
    );
}

#[test]
fn search_and_resize_are_observable() {
    let lines: Vec<String> = (0..30).map(|i| format!("row {i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut mode = mode_at(&lines, Pos::new(29, 0));

    assert!(mode.set_search(Search::new("row 3", Direction::Forward)));
    assert_eq!(mode.search().map(|s| s.pattern.as_str()), Some("row 3"));

    mode.resize(4);
    assert_eq!(mode.viewport().height, 4);
    assert!(mode.viewport().top <= mode.cursor().row);
    assert!(mode.cursor().row < mode.viewport().bottom());
}

#[test]
fn exclusive_motion_stops_before_punctuation_and_around_takes_the_brackets() {
    let mut forward = mode_at(&["ab.cd"], Pos::new(0, 0));
    assert_eq!(
        feed_all(
            &mut forward,
            &[Token::Yank, Token::Motion(Motion::WordForward)]
        ),
        Effect::Yank("ab".into())
    );
    let mut backward = mode_at(&["ab.cd"], Pos::new(0, 3));
    assert_eq!(
        feed_all(
            &mut backward,
            &[Token::Yank, Token::Motion(Motion::WordBackward)]
        ),
        Effect::Yank(".".into())
    );
    let mut around = mode_at(&["(foo) bar"], Pos::new(0, 2));
    assert_eq!(
        feed_all(
            &mut around,
            &[Token::Yank, Token::Around, Token::Object(ObjectKind::Paren)]
        ),
        Effect::Yank("(foo)".into())
    );
}
