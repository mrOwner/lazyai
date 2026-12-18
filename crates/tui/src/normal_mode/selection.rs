use crate::normal_mode::{Grid, Pos};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionKind {
    Char,
    Line,
    Block,
}

/// A normalized selection: `start <= end`, both ends inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: Pos,
    pub end: Pos,
    pub kind: SelectionKind,
}

impl Selection {
    pub fn new(a: Pos, b: Pos, kind: SelectionKind) -> Self {
        let (start, end) = match kind {
            SelectionKind::Block => (
                Pos::new(a.row.min(b.row), a.col.min(b.col)),
                Pos::new(a.row.max(b.row), a.col.max(b.col)),
            ),
            SelectionKind::Char | SelectionKind::Line => (a.min(b), a.max(b)),
        };
        Self { start, end, kind }
    }

    pub fn contains(&self, pos: Pos) -> bool {
        match self.kind {
            SelectionKind::Char => self.start <= pos && pos <= self.end,
            SelectionKind::Line => (self.start.row..=self.end.row).contains(&pos.row),
            SelectionKind::Block => {
                (self.start.row..=self.end.row).contains(&pos.row)
                    && (self.start.col..=self.end.col).contains(&pos.col)
            }
        }
    }

    /// Selected text with trailing blanks trimmed from every line.
    /// Line selections end with a newline.
    pub fn text(&self, grid: &Grid) -> String {
        let rows = self.start.row..=self.end.row;
        let lines: Vec<String> = match self.kind {
            SelectionKind::Line => rows.map(|row| grid.line_text(row)).collect(),
            SelectionKind::Block => rows
                .map(|row| grid.slice_text(row, self.start.col, self.end.col))
                .collect(),
            SelectionKind::Char => rows
                .map(|row| {
                    let from = if row == self.start.row {
                        self.start.col
                    } else {
                        0
                    };
                    let to = if row == self.end.row {
                        self.end.col
                    } else {
                        usize::MAX
                    };
                    grid.slice_text(row, from, to)
                })
                .collect(),
        };
        let mut text = lines.join("\n");
        if self.kind == SelectionKind::Line {
            text.push('\n');
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::from_lines(&["first line  ", "second line", "third"])
    }

    #[test]
    fn char_selection_spans_rows_from_start_col_to_end_col() {
        let selection = Selection::new(Pos::new(1, 3), Pos::new(0, 6), SelectionKind::Char);
        assert_eq!(selection.start, Pos::new(0, 6));
        assert_eq!(selection.text(&grid()), "line\nseco");
        assert!(selection.contains(Pos::new(0, 40)));
        assert!(!selection.contains(Pos::new(1, 4)));
    }

    #[test]
    fn line_selection_takes_whole_rows_and_ends_with_newline() {
        let selection = Selection::new(Pos::new(0, 5), Pos::new(1, 0), SelectionKind::Line);
        assert_eq!(selection.text(&grid()), "first line\nsecond line\n");
    }

    #[test]
    fn block_selection_takes_a_rectangle() {
        let selection = Selection::new(Pos::new(2, 0), Pos::new(0, 3), SelectionKind::Block);
        assert_eq!(selection.text(&grid()), "firs\nseco\nthir");
        assert!(!selection.contains(Pos::new(1, 4)));
    }
}
