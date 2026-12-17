use super::*;

fn text(lines: &[&str], pos: Pos, kind: ObjectKind, scope: Scope) -> Option<String> {
    let grid = Grid::from_lines(lines);
    select(&grid, pos, kind, scope).map(|s| s.text(&grid))
}

#[test]
fn iw_and_aw_select_the_word_and_its_trailing_blanks() {
    let lines = ["say hello  world"];
    assert_eq!(
        text(&lines, Pos::new(0, 5), ObjectKind::Word, Scope::Inner).as_deref(),
        Some("hello")
    );
    let grid = Grid::from_lines(&lines);
    let around = select(&grid, Pos::new(0, 5), ObjectKind::Word, Scope::Around).unwrap();
    assert_eq!((around.start.col, around.end.col), (4, 10));
}

#[test]
fn iq_selects_inside_the_enclosing_quote_of_any_kind() {
    let lines = ["say \"hello world\" now"];
    assert_eq!(
        text(&lines, Pos::new(0, 7), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("hello world")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 7), ObjectKind::AnyQuote, Scope::Around).as_deref(),
        Some("\"hello world\"")
    );
}

#[test]
fn iq_outside_quotes_targets_the_next_pair_to_the_right() {
    let lines = ["run `cargo test` then 'x'"];
    assert_eq!(
        text(&lines, Pos::new(0, 0), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("cargo test")
    );
}

#[test]
fn iq_prefers_the_innermost_pair_containing_the_cursor() {
    let lines = ["echo \"it is 'quoted' here\""];
    assert_eq!(
        text(&lines, Pos::new(0, 15), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("quoted")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 8), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("it is 'quoted' here")
    );
}

#[test]
fn escaped_quotes_do_not_close_a_pair() {
    let lines = [r#"x = "a \" b" end"#];
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 6),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some(r#"a \" b"#)
    );
}

#[test]
fn brackets_match_nested_pairs_across_lines() {
    let lines = ["call(a, (b),", "  c)"];
    assert_eq!(
        text(&lines, Pos::new(1, 2), ObjectKind::Paren, Scope::Around).as_deref(),
        Some("(a, (b),\n  c)")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 9), ObjectKind::Paren, Scope::Inner).as_deref(),
        Some("b")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 0), ObjectKind::Brace, Scope::Inner),
        None
    );
}

#[test]
fn paragraph_is_the_run_of_non_blank_lines() {
    let lines = ["a", "b", "", "c"];
    assert_eq!(
        text(&lines, Pos::new(1, 0), ObjectKind::Paragraph, Scope::Inner).as_deref(),
        Some("a\nb\n")
    );
    assert_eq!(
        text(&lines, Pos::new(1, 0), ObjectKind::Paragraph, Scope::Around).as_deref(),
        Some("a\nb\n\n")
    );
}

#[test]
fn code_block_inside_fences_excludes_the_fences_for_inner() {
    let lines = [
        "text",
        "```rust",
        "fn main() {}",
        "",
        "let x = 1;",
        "```",
        "after",
    ];
    assert_eq!(
        text(&lines, Pos::new(2, 0), ObjectKind::CodeBlock, Scope::Inner).as_deref(),
        Some("fn main() {}\n\nlet x = 1;\n")
    );
    assert_eq!(
        text(&lines, Pos::new(2, 0), ObjectKind::CodeBlock, Scope::Around).as_deref(),
        Some("```rust\nfn main() {}\n\nlet x = 1;\n```\n")
    );
}

#[test]
fn code_block_without_fences_is_the_run_indented_at_least_as_deep_as_the_cursor_line() {
    let lines = [
        "Here is code:",
        "",
        "    fn main() {",
        "        run();",
        "",
        "    }",
        "",
        "Done.",
    ];
    assert_eq!(
        text(&lines, Pos::new(3, 8), ObjectKind::CodeBlock, Scope::Inner).as_deref(),
        Some("run();")
    );
    assert_eq!(
        text(&lines, Pos::new(2, 4), ObjectKind::CodeBlock, Scope::Inner).as_deref(),
        Some("fn main() {\n    run();\n\n}")
    );
    assert_eq!(
        text(&lines, Pos::new(2, 4), ObjectKind::CodeBlock, Scope::Around).as_deref(),
        Some("    fn main() {\n        run();\n\n    }\n")
    );
}

#[test]
fn code_block_with_a_box_border_strips_the_border_for_inner() {
    let lines = ["  │ let a = 1;", "  │ let b = 2;", "  done"];
    assert_eq!(
        text(&lines, Pos::new(0, 6), ObjectKind::CodeBlock, Scope::Inner).as_deref(),
        Some("let a = 1;\nlet b = 2;")
    );
}

#[test]
fn words_at_the_edges_of_the_line() {
    let lines = ["foo bar"];
    assert_eq!(
        text(&lines, Pos::new(0, 0), ObjectKind::Word, Scope::Inner).as_deref(),
        Some("foo")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 6), ObjectKind::Word, Scope::Inner).as_deref(),
        Some("bar")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 5), ObjectKind::Word, Scope::Around).as_deref(),
        Some(" bar")
    );
    let grid = Grid::from_lines(&["a   b"]);
    let blank = select(&grid, Pos::new(0, 2), ObjectKind::Word, Scope::Around).unwrap();
    assert_eq!((blank.start.col, blank.end.col), (1, 3));
    let grid = Grid::from_lines(&lines);
    let last = select(&grid, Pos::new(0, 5), ObjectKind::Word, Scope::Around).unwrap();
    assert_eq!((last.start.col, last.end.col), (3, 6));
    assert_eq!(
        text(&lines, Pos::new(0, 9), ObjectKind::Word, Scope::Inner),
        None
    );
    assert_eq!(
        text(&["foo"], Pos::new(0, 1), ObjectKind::Word, Scope::Around).as_deref(),
        Some("foo")
    );
}

#[test]
fn quotes_skip_escaped_ones_and_need_content_inside() {
    let lines = [r#"say "a \"b\" c" and "" or "x""#];
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 6),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some(r#"a \"b\" c"#)
    );
    let empty = lines[0].find("\"\"").unwrap();
    assert_eq!(
        text(
            &lines,
            Pos::new(0, empty),
            ObjectKind::DoubleQuote,
            Scope::Inner
        ),
        None
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, empty),
            ObjectKind::DoubleQuote,
            Scope::Around
        )
        .as_deref(),
        Some("\"\"")
    );
    let one = lines[0].rfind('x').unwrap();
    assert_eq!(
        text(
            &lines,
            Pos::new(0, one),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some("x")
    );
}

#[test]
fn quote_on_its_own_delimiters_and_next_pair_to_the_right() {
    let lines = [r#"pre "one" mid "two" end"#];
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 4),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some("one")
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 8),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some("one")
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 10),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some("two")
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 0),
            ObjectKind::DoubleQuote,
            Scope::Inner
        )
        .as_deref(),
        Some("one")
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, 21),
            ObjectKind::DoubleQuote,
            Scope::Inner
        ),
        None
    );
}

#[test]
fn any_quote_prefers_the_innermost_then_the_nearest_to_the_right() {
    let lines = [r#"x `far` 'near' "a 'b' c""#];
    let b = lines[0].find('b').unwrap();
    let a = lines[0].find("a '").unwrap();
    assert_eq!(
        text(&lines, Pos::new(0, b), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("b")
    );
    assert_eq!(
        text(&lines, Pos::new(0, a), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("a 'b' c")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 0), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("far")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 7), ObjectKind::AnyQuote, Scope::Inner).as_deref(),
        Some("near")
    );
}

#[test]
fn brackets_skip_nested_pairs_and_work_from_the_closing_bracket() {
    let lines = ["f(a, (b), c)"];
    let c = lines[0].find('c').unwrap();
    let inner_close = lines[0].find(')').unwrap();
    assert_eq!(
        text(&lines, Pos::new(0, c), ObjectKind::Paren, Scope::Inner).as_deref(),
        Some("a, (b), c")
    );
    assert_eq!(
        text(
            &lines,
            Pos::new(0, inner_close),
            ObjectKind::Paren,
            Scope::Inner
        )
        .as_deref(),
        Some("b")
    );
    assert_eq!(
        text(&lines, Pos::new(0, 1), ObjectKind::Paren, Scope::Around).as_deref(),
        Some("(a, (b), c)")
    );
}

#[test]
fn paragraph_reaches_the_last_row() {
    let lines = ["x", "", "a", "b"];
    assert_eq!(
        text(&lines, Pos::new(3, 0), ObjectKind::Paragraph, Scope::Inner).as_deref(),
        Some("a\nb\n")
    );
    assert_eq!(
        text(
            &["a", "", ""],
            Pos::new(0, 0),
            ObjectKind::Paragraph,
            Scope::Around
        )
        .as_deref(),
        Some("a\n\n\n")
    );
}

#[test]
fn fenced_block_edges() {
    let lines = ["```", "```", "", "```rust", "let x = 1;", "```"];
    assert_eq!(
        text(&lines, Pos::new(0, 0), ObjectKind::CodeBlock, Scope::Inner),
        None
    );
    assert_eq!(
        text(&lines, Pos::new(3, 0), ObjectKind::CodeBlock, Scope::Inner).as_deref(),
        Some("let x = 1;\n")
    );
    assert_eq!(
        text(&lines, Pos::new(5, 0), ObjectKind::CodeBlock, Scope::Around).as_deref(),
        Some("```rust\nlet x = 1;\n```\n")
    );
}

#[test]
fn bordered_block_content_starts_after_the_border_and_one_space() {
    assert_eq!(
        text(
            &["│ code", "│ more"],
            Pos::new(0, 2),
            ObjectKind::CodeBlock,
            Scope::Inner
        )
        .as_deref(),
        Some("code\nmore")
    );
    assert_eq!(
        text(
            &["│x", "│y"],
            Pos::new(0, 1),
            ObjectKind::CodeBlock,
            Scope::Inner
        )
        .as_deref(),
        Some("x\ny")
    );
}
