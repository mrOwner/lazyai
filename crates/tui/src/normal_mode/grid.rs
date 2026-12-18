use domain::ports::History;
use unicode_width::UnicodeWidthChar;

use crate::normal_mode::Pos;

pub(crate) const CONTINUATION: char = '\0';

/// Plain text of a terminal history, one `char` per screen cell so columns
/// match the screen. The right half of a wide character is a continuation cell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grid {
    rows: Vec<Vec<char>>,
}

impl Grid {
    pub fn from_history(history: &History) -> Self {
        let rows = history
            .rows
            .iter()
            .map(|cells| {
                let mut row = Vec::with_capacity(cells.len());
                for cell in cells {
                    let previous_is_wide = row
                        .last()
                        .is_some_and(|&c: &char| c.width().unwrap_or(1) > 1);
                    let ch = match cell.text.chars().next() {
                        Some(ch) => ch,
                        None if previous_is_wide => CONTINUATION,
                        None => ' ',
                    };
                    row.push(ch);
                }
                row
            })
            .collect();
        Self { rows }
    }

    pub fn from_lines(lines: &[&str]) -> Self {
        let rows = lines
            .iter()
            .map(|line| {
                let mut row = Vec::new();
                for ch in line.chars() {
                    row.push(ch);
                    if ch.width().unwrap_or(1) > 1 {
                        row.push(CONTINUATION);
                    }
                }
                row
            })
            .collect();
        Self { rows }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Index of the first row that was on screen when the grid was taken.
    /// Length of the row in cells, trailing blanks excluded.
    pub fn row_len(&self, row: usize) -> usize {
        self.rows.get(row).map_or(0, |cells| {
            cells
                .iter()
                .rposition(|&c| c != ' ' && c != CONTINUATION)
                .map_or(0, |i| {
                    let mut end = i + 1;
                    while cells.get(end) == Some(&CONTINUATION) {
                        end += 1;
                    }
                    end
                })
        })
    }

    /// The character in a cell; a blank for cells past the end of the row.
    pub fn char_at(&self, pos: Pos) -> char {
        self.rows
            .get(pos.row)
            .and_then(|cells| cells.get(pos.col))
            .copied()
            .unwrap_or(' ')
    }

    pub fn line_text(&self, row: usize) -> String {
        self.slice_text(row, 0, usize::MAX)
    }

    /// Text of the cells `start..=end` of a row, trailing blanks trimmed.
    pub fn slice_text(&self, row: usize, start: usize, end: usize) -> String {
        let len = self.row_len(row);
        if start >= len {
            return String::new();
        }
        let end = end.min(len - 1);
        self.rows[row][start..=end]
            .iter()
            .filter(|&&c| c != CONTINUATION)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    pub(crate) fn indentation(&self, row: usize) -> usize {
        (0..self.row_len(row))
            .find(|&col| self.char_at(Pos::new(row, col)) != ' ')
            .unwrap_or(0)
    }

    pub(crate) fn is_blank(&self, row: usize) -> bool {
        self.row_len(row) == 0
    }

    pub(crate) fn last_row(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }

    pub(crate) fn last_non_blank_row(&self) -> usize {
        (0..self.rows.len())
            .rev()
            .find(|&row| !self.is_blank(row))
            .unwrap_or(0)
    }

    pub(crate) fn next_pos(&self, pos: Pos) -> Option<Pos> {
        if pos.col + 1 < self.row_len(pos.row) {
            Some(Pos::new(pos.row, pos.col + 1))
        } else if pos.row + 1 < self.rows.len() {
            Some(Pos::new(pos.row + 1, 0))
        } else {
            None
        }
    }

    pub(crate) fn prev_pos(&self, pos: Pos) -> Option<Pos> {
        if pos.col > 0 {
            let last = self.row_len(pos.row).saturating_sub(1);
            Some(Pos::new(pos.row, (pos.col - 1).min(last)))
        } else if pos.row > 0 {
            let row = pos.row - 1;
            Some(Pos::new(row, self.row_len(row).saturating_sub(1)))
        } else {
            None
        }
    }

    /// Row text without continuation cells, with the cell column of every byte.
    pub(crate) fn indexed_line(&self, row: usize) -> (String, Vec<usize>) {
        let mut text = String::new();
        let mut cols = Vec::new();
        for col in 0..self.row_len(row) {
            let ch = self.char_at(Pos::new(row, col));
            if ch == CONTINUATION {
                continue;
            }
            text.push(ch);
            cols.extend(std::iter::repeat_n(col, ch.len_utf8()));
        }
        cols.push(self.row_len(row));
        (text, cols)
    }
}

#[cfg(test)]
mod tests {
    use domain::Cell;

    use super::*;

    fn cell(text: &str) -> Cell {
        Cell {
            text: text.into(),
            ..Cell::default()
        }
    }

    #[test]
    fn from_history_keeps_wide_chars_aligned_with_screen_columns() {
        let history = History {
            rows: vec![vec![cell("你"), cell(""), cell("a"), cell(""), cell("")]],
            screen_start: 0,
        };
        let grid = Grid::from_history(&history);

        assert_eq!(grid.char_at(Pos::new(0, 2)), 'a');
        assert_eq!(grid.row_len(0), 3);
        assert_eq!(grid.line_text(0), "你a");
    }

    #[test]
    fn row_len_ignores_trailing_blanks_and_slices_trim_them() {
        let grid = Grid::from_lines(&["  hello   "]);
        assert_eq!(grid.row_len(0), 7);
        assert_eq!(grid.indentation(0), 2);
        assert_eq!(grid.slice_text(0, 2, 100), "hello");
    }

    #[test]
    fn next_and_prev_cross_rows_and_visit_empty_rows_once() {
        let grid = Grid::from_lines(&["ab", "", "c"]);
        assert_eq!(grid.next_pos(Pos::new(0, 1)), Some(Pos::new(1, 0)));
        assert_eq!(grid.next_pos(Pos::new(1, 0)), Some(Pos::new(2, 0)));
        assert_eq!(grid.next_pos(Pos::new(2, 0)), None);
        assert_eq!(grid.prev_pos(Pos::new(1, 0)), Some(Pos::new(0, 1)));
    }

    #[test]
    fn wide_characters_take_two_cells_in_lines_too() {
        let grid = Grid::from_lines(&["a漢", "b"]);

        assert_eq!(grid.row_len(0), 3);
        assert_eq!(grid.char_at(Pos::new(0, 1)), '漢');
        assert_eq!(grid.char_at(Pos::new(0, 2)), CONTINUATION);
        assert_eq!(grid.line_text(0), "a漢");
        assert_eq!(grid.row_len(1), 1);
    }

    #[test]
    fn last_non_blank_row_skips_trailing_blank_rows() {
        assert_eq!(
            Grid::from_lines(&["a", "b", "  ", ""]).last_non_blank_row(),
            1
        );
        assert_eq!(Grid::from_lines(&["", "", "x"]).last_non_blank_row(), 2);
        assert_eq!(Grid::from_lines(&["", ""]).last_non_blank_row(), 0);
    }
}
