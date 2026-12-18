use std::ops::Range;

use crate::normal_mode::grid::CONTINUATION;
use crate::normal_mode::{Grid, Pos};

/// A literal search with smart case: case-insensitive unless the pattern has an uppercase letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    pub pattern: String,
    pub forward: bool,
}

impl Search {
    pub fn new(pattern: impl Into<String>, forward: bool) -> Self {
        Self {
            pattern: pattern.into(),
            forward,
        }
    }

    fn needle(&self) -> Vec<char> {
        let sensitive = self.case_sensitive();
        self.pattern.chars().map(|c| fold(c, sensitive)).collect()
    }

    fn case_sensitive(&self) -> bool {
        self.pattern.chars().any(char::is_uppercase)
    }
}

fn fold(c: char, sensitive: bool) -> char {
    if sensitive {
        c
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

fn row_matches(grid: &Grid, row: usize, search: &Search) -> Vec<(Pos, usize)> {
    let needle = search.needle();
    if needle.is_empty() {
        return Vec::new();
    }
    let sensitive = search.case_sensitive();
    let cells: Vec<(usize, char)> = (0..grid.row_len(row))
        .map(|col| (col, grid.char_at(Pos::new(row, col))))
        .filter(|&(_, c)| c != CONTINUATION)
        .map(|(col, c)| (col, fold(c, sensitive)))
        .collect();
    cells
        .windows(needle.len())
        .filter(|window| window.iter().map(|&(_, c)| c).eq(needle.iter().copied()))
        .map(|window| {
            let start = window[0].0;
            let last = window[window.len() - 1].0;
            (Pos::new(row, start), last + 1 - start)
        })
        .collect()
}

/// Every match in the given rows, as start position and length in cells.
pub fn matches_in(grid: &Grid, rows: Range<usize>, search: &Search) -> Vec<(Pos, usize)> {
    rows.take_while(|&row| row < grid.row_count())
        .flat_map(|row| row_matches(grid, row, search))
        .collect()
}

/// The next match after `from` in the search direction (flipped by `reverse`), wrapping around.
pub fn find_next(grid: &Grid, from: Pos, search: &Search, reverse: bool) -> Option<Pos> {
    let all: Vec<Pos> = matches_in(grid, 0..grid.row_count(), search)
        .into_iter()
        .map(|(pos, _)| pos)
        .collect();
    if search.forward != reverse {
        all.iter()
            .copied()
            .find(|&p| p > from)
            .or(all.first().copied())
    } else {
        all.iter()
            .rev()
            .copied()
            .find(|&p| p < from)
            .or(all.last().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::from_lines(&["Error here", "no error", "ERROR again"])
    }

    #[test]
    fn lowercase_pattern_matches_any_case() {
        let found = matches_in(&grid(), 0..3, &Search::new("error", true));
        let rows: Vec<_> = found.iter().map(|(p, _)| p.row).collect();
        assert_eq!(rows, [0, 1, 2]);
        assert_eq!(found[1], (Pos::new(1, 3), 5));
    }

    #[test]
    fn uppercase_in_pattern_makes_it_case_sensitive() {
        let found = matches_in(&grid(), 0..3, &Search::new("ERROR", true));
        assert_eq!(found, [(Pos::new(2, 0), 5)]);
    }

    #[test]
    fn find_next_wraps_in_both_directions() {
        let grid = grid();
        let forward = Search::new("error", true);
        assert_eq!(
            find_next(&grid, Pos::new(2, 0), &forward, false),
            Some(Pos::new(0, 0))
        );
        assert_eq!(
            find_next(&grid, Pos::new(0, 0), &forward, true),
            Some(Pos::new(2, 0))
        );
        let backward = Search::new("error", false);
        assert_eq!(
            find_next(&grid, Pos::new(1, 3), &backward, false),
            Some(Pos::new(0, 0))
        );
        assert_eq!(
            find_next(&grid, Pos::new(0, 0), &Search::new("zzz", true), false),
            None
        );
    }
}
