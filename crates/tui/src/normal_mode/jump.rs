use std::ops::Range;

use crate::normal_mode::hints::ALPHABET;
use crate::normal_mode::{Grid, Pos, Search, matches_in};

/// A match of the text typed after `s`, with the label that jumps to it.
/// Targets beyond the available labels have none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTarget {
    pub pos: Pos,
    pub len: usize,
    pub label: Option<char>,
}

/// Matches of `pattern` in `rows`, nearest to `cursor` first. A letter that
/// follows any match is never a label, so typing it extends the pattern.
pub fn jump_targets(
    grid: &Grid,
    rows: Range<usize>,
    cursor: Pos,
    pattern: &str,
) -> Vec<JumpTarget> {
    let mut matches = matches_in(grid, rows, &Search::new(pattern, true));
    matches.sort_by_key(|(pos, _)| (pos.row.abs_diff(cursor.row), pos.col.abs_diff(cursor.col)));
    let following: Vec<char> = matches
        .iter()
        .map(|(pos, len)| grid.char_at(Pos::new(pos.row, pos.col + len)))
        .flat_map(char::to_lowercase)
        .collect();
    let mut labels = ALPHABET.chars().filter(|c| !following.contains(c));
    matches
        .into_iter()
        .map(|(pos, len)| JumpTarget {
            pos,
            len,
            label: labels.next(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(lines: &[&str], cursor: Pos, pattern: &str) -> Vec<(Pos, Option<char>)> {
        let grid = Grid::from_lines(lines);
        jump_targets(&grid, 0..lines.len(), cursor, pattern)
            .into_iter()
            .map(|t| (t.pos, t.label))
            .collect()
    }

    #[test]
    fn nearest_matches_get_the_first_labels() {
        let found = targets(&["ab ab", "", "ab"], Pos::new(2, 0), "ab");

        assert_eq!(
            found,
            [
                (Pos::new(2, 0), Some('a')),
                (Pos::new(0, 0), Some('s')),
                (Pos::new(0, 3), Some('d')),
            ]
        );
    }

    #[test]
    fn letters_that_continue_a_match_are_not_labels() {
        let found = targets(&["xa xs xD"], Pos::new(0, 0), "x");

        assert_eq!(
            found,
            [
                (Pos::new(0, 0), Some('f')),
                (Pos::new(0, 3), Some('g')),
                (Pos::new(0, 6), Some('h')),
            ]
        );
    }

    #[test]
    fn matching_ignores_case_unless_the_pattern_has_uppercase() {
        assert_eq!(targets(&["Foo foo"], Pos::new(0, 0), "foo").len(), 2);
        assert_eq!(
            targets(&["Foo foo"], Pos::new(0, 0), "Foo"),
            [(Pos::new(0, 0), Some('a'))]
        );
    }

    #[test]
    fn targets_beyond_the_alphabet_have_no_label_and_empty_text_matches_nothing() {
        let line = "x".repeat(ALPHABET.len() + 3);
        let found = targets(&[&line], Pos::new(0, 0), "x");

        assert_eq!(found.iter().filter(|(_, label)| label.is_none()).count(), 4);
        assert!(targets(&["abc"], Pos::new(0, 0), "").is_empty());
    }
}
