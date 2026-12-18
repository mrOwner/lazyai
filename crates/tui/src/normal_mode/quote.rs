const DECORATIONS: &[char] = &['⏺', '⎿', '●', '❯', '│', '┃', '▏', '•'];

/// Formats text as a Markdown quote followed by an empty line for the reply.
/// Bullets and borders a TUI draws at line starts are left out of the quote.
pub fn quote(text: &str) -> String {
    let lines: Vec<String> = text
        .trim_end_matches('\n')
        .lines()
        .map(undecorate)
        .collect();
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| leading_whitespace(l))
        .min()
        .unwrap_or(0);
    let body: Vec<String> = lines
        .iter()
        .map(|line| line.chars().skip(indent).collect::<String>())
        .map(|line| line.trim_end().to_string())
        .map(|line| {
            if line.trim().is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect();
    format!("{}\n\n", body.join("\n"))
}

fn leading_whitespace(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

fn undecorate(line: &str) -> String {
    let indent = line.len() - line.trim_start().len();
    match line[indent..].strip_prefix(DECORATIONS) {
        Some(rest) => format!("{} {rest}", &line[..indent]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_every_line_and_leaves_room_for_the_reply() {
        assert_eq!(quote("one\n\ntwo\n"), "> one\n>\n> two\n\n");
    }

    #[test]
    fn drops_tui_bullets_and_common_indentation() {
        assert_eq!(quote("⏺ hello \"world\"   "), "> hello \"world\"\n\n");
        assert_eq!(quote("  ⎿  first\n     second"), "> first\n> second\n\n");
    }

    #[test]
    fn mixed_unicode_indentation_keeps_every_line() {
        assert_eq!(quote("\u{3000}a\n  b"), "> a\n>  b\n\n");
    }
}
