use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::normal_mode::{Grid, Pos};

/// Something worth copying on screen, with the label to type to pick it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub label: String,
    pub start: Pos,
    pub text: String,
}

const LOCATION: &str = r"(?::\d+(?::\d+)?)?";

static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let segment = r"[\w.\-@+~]";
    [
        r#"(?:https?|ftp|file|ssh|git)://[^\s<>"'`]+"#.to_string(),
        r"git@[\w.\-]+:[\w./\-]+".to_string(),
        r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b"
            .to_string(),
        format!(r"(?:~|\.{{1,2}})?/{segment}+(?:/{segment}*)*{LOCATION}"),
        format!(r"\b[\w\-@+]+(?:/[\w.\-@+]+)*/[\w\-@+]*\.[A-Za-z0-9]+{LOCATION}"),
        r"\b[\w\-]+\.[A-Za-z]{1,8}:\d+(?::\d+)?\b".to_string(),
        r"\b(?:\d{1,3}\.){3}\d{1,3}\b".to_string(),
        r"\b[0-9a-f]{7,40}\b".to_string(),
    ]
    .iter()
    .filter_map(|pattern| Regex::new(pattern).ok())
    .collect()
});

fn is_sha(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_hexdigit())
        && text.chars().any(|c| c.is_ascii_digit())
        && text.chars().any(|c| c.is_ascii_alphabetic())
}

fn accept(text: &str, pattern_index: usize) -> bool {
    let sha_pattern = PATTERNS.len() - 1;
    pattern_index != sha_pattern || is_sha(text)
}

fn trim_trailing_punctuation(text: &str) -> &str {
    text.trim_end_matches(['.', ',', ';', ':', ')', ']', '}', '!', '?'])
}

fn row_targets(grid: &Grid, row: usize) -> Vec<(Pos, String)> {
    let (line, cols) = grid.indexed_line(row);
    let mut taken: Vec<Range<usize>> = Vec::new();
    let mut found = Vec::new();
    for (index, pattern) in PATTERNS.iter().enumerate() {
        for m in pattern.find_iter(&line) {
            let text = trim_trailing_punctuation(m.as_str());
            let range = m.start()..m.start() + text.len();
            let overlaps = taken
                .iter()
                .any(|t| t.start < range.end && range.start < t.end);
            let glued = text.starts_with('/')
                && line[..range.start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.');
            if text.len() < 2 || overlaps || glued || !accept(text, index) {
                continue;
            }
            taken.push(range.clone());
            found.push((Pos::new(row, cols[range.start]), text.to_string()));
        }
    }
    found.sort_by_key(|(pos, _)| pos.col);
    found
}

fn labels(count: usize, letters: &[char]) -> Vec<String> {
    if count <= letters.len() {
        return letters
            .iter()
            .take(count)
            .map(ToString::to_string)
            .collect();
    }
    letters
        .iter()
        .flat_map(|&a| letters.iter().map(move |&b| format!("{a}{b}")))
        .take(count)
        .collect()
}

/// The copy target that covers `pos`, such as a URL or a path.
pub fn target_at(grid: &Grid, pos: Pos) -> Option<String> {
    if pos.row >= grid.row_count() {
        return None;
    }
    row_targets(grid, pos.row)
        .into_iter()
        .find(|(start, text)| (start.col..start.col + text.chars().count()).contains(&pos.col))
        .map(|(_, text)| text)
}

/// Copy targets in the given rows, labelled with letters of `alphabet`. Equal
/// texts share a label; targets nearer the bottom get labels first.
pub fn find(grid: &Grid, rows: Range<usize>, alphabet: &[char]) -> Vec<Hint> {
    let targets: Vec<(Pos, String)> = rows
        .take_while(|&row| row < grid.row_count())
        .flat_map(|row| row_targets(grid, row))
        .collect();
    let mut order: Vec<&str> = Vec::new();
    for (_, text) in targets.iter().rev() {
        if !order.contains(&text.as_str()) {
            order.push(text);
        }
    }
    let by_text: HashMap<&str, String> = order
        .iter()
        .copied()
        .zip(labels(order.len(), alphabet))
        .collect();
    targets
        .iter()
        .filter_map(|(pos, text)| {
            by_text.get(text.as_str()).map(|label| Hint {
                label: label.clone(),
                start: *pos,
                text: text.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normal_mode::LABELS;

    fn latin() -> Vec<char> {
        LABELS.chars().collect()
    }

    fn texts(lines: &[&str]) -> Vec<String> {
        let grid = Grid::from_lines(lines);
        find(&grid, 0..lines.len(), &latin())
            .into_iter()
            .map(|h| h.text)
            .collect()
    }

    #[test]
    fn finds_urls_paths_with_locations_shas_uuids_and_ips() {
        let found = texts(&[
            "see https://github.com/org/repo/pull/12. now",
            "error in src/main.rs:42:7 and ~/notes/todo.md",
            "commit 3f2a9c1 by deadbeef",
            "id 123e4567-e89b-12d3-a456-426614174000 at 10.0.0.1",
            "lib.rs:9 failed",
        ]);
        assert_eq!(
            found,
            [
                "https://github.com/org/repo/pull/12",
                "src/main.rs:42:7",
                "~/notes/todo.md",
                "3f2a9c1",
                "123e4567-e89b-12d3-a456-426614174000",
                "10.0.0.1",
                "lib.rs:9",
            ]
        );
    }

    #[test]
    fn sha_needs_both_a_digit_and_a_letter() {
        assert!(texts(&["cafebabe 1234567"]).is_empty());
    }

    #[test]
    fn labels_are_unique_per_text_and_bottom_targets_get_the_first_ones() {
        let grid = Grid::from_lines(&["/tmp/a /tmp/b", "/tmp/a"]);
        let hints = find(&grid, 0..2, &latin());
        let label = |text: &str| hints.iter().find(|h| h.text == text).unwrap().label.clone();
        assert_eq!(label("/tmp/a"), "a");
        assert_eq!(label("/tmp/b"), "s");
        assert_eq!(hints.iter().filter(|h| h.label == "a").count(), 2);
    }

    #[test]
    fn switches_to_two_letter_labels_when_single_letters_run_out() {
        let all = labels(30, &latin());
        assert_eq!(all.len(), 30);
        assert!(all.iter().all(|l| l.len() == 2));
        let unique: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(unique.len(), 30);
    }

    #[test]
    fn a_target_inside_another_is_not_hinted_twice_and_single_chars_are_skipped() {
        let found = texts(&["see https://x.io/a/b.rs now", "a / b", "x /tmp/file and/or"]);
        assert_eq!(found, ["https://x.io/a/b.rs", "/tmp/file"]);
    }

    #[test]
    fn labels_use_the_given_alphabet() {
        let grid = Grid::from_lines(&["/tmp/a /tmp/b"]);
        let labels: Vec<String> = find(&grid, 0..1, &['ф', 'ы'])
            .into_iter()
            .map(|h| h.label)
            .collect();
        assert_eq!(labels, ["ы", "ф"]);
    }

    #[test]
    fn rows_past_the_grid_are_ignored() {
        let grid = Grid::from_lines(&["/tmp/a"]);
        assert_eq!(find(&grid, 0..5, &latin()).len(), 1);
    }
}
