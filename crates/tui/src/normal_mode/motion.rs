use crate::normal_mode::grid::CONTINUATION;
use crate::normal_mode::{Grid, Pos, Viewport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordForward,
    WordBackward,
    WordEnd,
    BigWordForward,
    BigWordBackward,
    LineStart,
    FirstNonBlank,
    LineEnd,
    Top,
    Bottom,
    HalfPageUp,
    HalfPageDown,
    PageUp,
    PageDown,
    ScreenTop,
    ScreenMiddle,
    ScreenBottom,
}

impl Motion {
    /// Motions that move by whole lines, so an operator over them takes whole lines.
    pub fn is_linewise(self) -> bool {
        use Motion::{
            Bottom, Down, HalfPageDown, HalfPageUp, PageDown, PageUp, ScreenBottom, ScreenMiddle,
            ScreenTop, Top, Up,
        };
        matches!(
            self,
            Up | Down
                | Top
                | Bottom
                | HalfPageUp
                | HalfPageDown
                | PageUp
                | PageDown
                | ScreenTop
                | ScreenMiddle
                | ScreenBottom
        )
    }

    /// Motions whose target cell is part of the range an operator acts on.
    pub fn is_inclusive(self) -> bool {
        matches!(self, Self::WordEnd | Self::LineEnd)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharClass {
    EmptyLine,
    Blank,
    Word,
    Punct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordKind {
    Word,
    BigWord,
}

pub(crate) fn class_of(grid: &Grid, pos: Pos, kind: WordKind) -> CharClass {
    if grid.is_blank(pos.row) {
        return CharClass::EmptyLine;
    }
    match grid.char_at(pos) {
        ' ' | '\t' => CharClass::Blank,
        _ if kind == WordKind::BigWord => CharClass::Word,
        c if c.is_alphanumeric() || c == '_' || c == CONTINUATION => CharClass::Word,
        _ => CharClass::Punct,
    }
}

pub fn apply(grid: &Grid, pos: Pos, motion: Motion, viewport: Viewport) -> Pos {
    let last_row = grid.last_row();
    let height = viewport.height.max(1);
    let to_row = |row: usize| Pos::new(row.min(last_row), pos.col);
    let first_non_blank = |row: usize| Pos::new(row, grid.indentation(row));
    match motion {
        Motion::Left => Pos::new(pos.row, pos.col.saturating_sub(1)),
        Motion::Right => {
            let last = grid.row_len(pos.row).saturating_sub(1);
            Pos::new(
                pos.row,
                if pos.col >= last {
                    pos.col
                } else {
                    pos.col + 1
                },
            )
        }
        Motion::Up => to_row(pos.row.saturating_sub(1)),
        Motion::Down => to_row(pos.row + 1),
        Motion::WordForward => word_forward(grid, pos, WordKind::Word),
        Motion::BigWordForward => word_forward(grid, pos, WordKind::BigWord),
        Motion::WordBackward => word_backward(grid, pos, WordKind::Word),
        Motion::BigWordBackward => word_backward(grid, pos, WordKind::BigWord),
        Motion::WordEnd => word_end(grid, pos),
        Motion::LineStart => Pos::new(pos.row, 0),
        Motion::FirstNonBlank => first_non_blank(pos.row),
        Motion::LineEnd => Pos::new(pos.row, grid.row_len(pos.row).saturating_sub(1)),
        Motion::Top => first_non_blank(0),
        Motion::Bottom => first_non_blank(grid.last_non_blank_row()),
        Motion::HalfPageUp => to_row(pos.row.saturating_sub(height / 2)),
        Motion::HalfPageDown => to_row(pos.row + height / 2),
        Motion::PageUp => to_row(pos.row.saturating_sub(height)),
        Motion::PageDown => to_row(pos.row + height),
        Motion::ScreenTop => first_non_blank(viewport.top.min(last_row)),
        Motion::ScreenMiddle => first_non_blank((viewport.top + height / 2).min(last_row)),
        Motion::ScreenBottom => first_non_blank((viewport.top + height - 1).min(last_row)),
    }
}

fn word_forward(grid: &Grid, start: Pos, kind: WordKind) -> Pos {
    let start_class = class_of(grid, start, kind);
    let mut pos = start;
    loop {
        let Some(next) = grid.next_pos(pos) else {
            return pos;
        };
        pos = next;
        if next.row != start.row || class_of(grid, next, kind) != start_class {
            break;
        }
    }
    while class_of(grid, pos, kind) == CharClass::Blank {
        match grid.next_pos(pos) {
            Some(next) => pos = next,
            None => return pos,
        }
    }
    pos
}

fn word_backward(grid: &Grid, start: Pos, kind: WordKind) -> Pos {
    let Some(mut pos) = grid.prev_pos(start) else {
        return start;
    };
    while class_of(grid, pos, kind) == CharClass::Blank {
        match grid.prev_pos(pos) {
            Some(prev) => pos = prev,
            None => return pos,
        }
    }
    let class = class_of(grid, pos, kind);
    while let Some(prev) = grid.prev_pos(pos) {
        if prev.row != pos.row || class_of(grid, prev, kind) != class {
            break;
        }
        pos = prev;
    }
    pos
}

fn word_end(grid: &Grid, start: Pos) -> Pos {
    let Some(mut pos) = grid.next_pos(start) else {
        return start;
    };
    while matches!(
        class_of(grid, pos, WordKind::Word),
        CharClass::Blank | CharClass::EmptyLine
    ) {
        match grid.next_pos(pos) {
            Some(next) => pos = next,
            None => return pos,
        }
    }
    let class = class_of(grid, pos, WordKind::Word);
    while let Some(next) = grid.next_pos(pos) {
        if next.row != pos.row || class_of(grid, next, WordKind::Word) != class {
            break;
        }
        pos = next;
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lines: &[&str], from: Pos, motion: Motion) -> Pos {
        apply(
            &Grid::from_lines(lines),
            from,
            motion,
            Viewport { top: 0, height: 10 },
        )
    }

    #[test]
    fn w_stops_at_word_and_punctuation_starts_and_on_empty_lines() {
        let lines = ["foo.bar baz", "", "  qux"];
        assert_eq!(
            run(&lines, Pos::new(0, 0), Motion::WordForward),
            Pos::new(0, 3)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 3), Motion::WordForward),
            Pos::new(0, 4)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 4), Motion::WordForward),
            Pos::new(0, 8)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 8), Motion::WordForward),
            Pos::new(1, 0)
        );
        assert_eq!(
            run(&lines, Pos::new(1, 0), Motion::WordForward),
            Pos::new(2, 2)
        );
    }

    #[test]
    fn big_w_skips_punctuation_inside_words() {
        let lines = ["foo.bar baz"];
        assert_eq!(
            run(&lines, Pos::new(0, 0), Motion::BigWordForward),
            Pos::new(0, 8)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 8), Motion::BigWordBackward),
            Pos::new(0, 0)
        );
    }

    #[test]
    fn b_and_e_move_to_word_boundaries_across_lines() {
        let lines = ["alpha beta", "gamma"];
        assert_eq!(
            run(&lines, Pos::new(1, 0), Motion::WordBackward),
            Pos::new(0, 6)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 7), Motion::WordBackward),
            Pos::new(0, 6)
        );
        assert_eq!(run(&lines, Pos::new(0, 0), Motion::WordEnd), Pos::new(0, 4));
        assert_eq!(run(&lines, Pos::new(0, 9), Motion::WordEnd), Pos::new(1, 4));
    }

    #[test]
    fn line_motions_and_vertical_moves_clamp_to_the_grid() {
        let lines = ["  indented line", "x", ""];
        assert_eq!(
            run(&lines, Pos::new(0, 5), Motion::FirstNonBlank),
            Pos::new(0, 2)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 5), Motion::LineEnd),
            Pos::new(0, 14)
        );
        assert_eq!(
            run(&lines, Pos::new(0, 5), Motion::LineStart),
            Pos::new(0, 0)
        );
        assert_eq!(run(&lines, Pos::new(2, 0), Motion::Down), Pos::new(2, 0));
        assert_eq!(run(&lines, Pos::new(0, 5), Motion::Bottom), Pos::new(1, 0));
        assert_eq!(run(&lines, Pos::new(1, 0), Motion::Top), Pos::new(0, 2));
        assert_eq!(run(&["abc"], Pos::new(0, 2), Motion::Right), Pos::new(0, 2));
        assert_eq!(run(&["abc"], Pos::new(0, 1), Motion::Right), Pos::new(0, 2));
    }

    fn column(rows: usize) -> Vec<String> {
        (0..rows).map(|i| format!("  line {i}")).collect()
    }

    fn page(from: usize, motion: Motion, top: usize, height: usize) -> Pos {
        let lines = column(40);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        apply(
            &Grid::from_lines(&lines),
            Pos::new(from, 4),
            motion,
            Viewport { top, height },
        )
    }

    #[test]
    fn page_motions_move_by_the_viewport_height_and_keep_the_column() {
        assert_eq!(page(12, Motion::HalfPageDown, 10, 10), Pos::new(17, 4));
        assert_eq!(page(12, Motion::HalfPageUp, 10, 9), Pos::new(8, 4));
        assert_eq!(page(12, Motion::PageDown, 10, 10), Pos::new(22, 4));
        assert_eq!(page(12, Motion::PageUp, 10, 10), Pos::new(2, 4));
        assert_eq!(page(3, Motion::HalfPageUp, 0, 10), Pos::new(0, 4));
        assert_eq!(page(35, Motion::PageDown, 30, 10), Pos::new(39, 4));
    }

    #[test]
    fn screen_motions_land_on_the_first_non_blank_of_visible_rows() {
        assert_eq!(page(12, Motion::ScreenTop, 10, 10), Pos::new(10, 2));
        assert_eq!(page(12, Motion::ScreenMiddle, 10, 10), Pos::new(15, 2));
        assert_eq!(page(12, Motion::ScreenMiddle, 10, 7), Pos::new(13, 2));
        assert_eq!(page(12, Motion::ScreenBottom, 10, 10), Pos::new(19, 2));
        assert_eq!(page(36, Motion::ScreenMiddle, 35, 10), Pos::new(39, 2));
        assert_eq!(page(36, Motion::ScreenBottom, 35, 10), Pos::new(39, 2));
    }

    #[test]
    fn underscores_belong_to_words_and_dots_do_not() {
        assert_eq!(
            run(&["foo_bar baz"], Pos::new(0, 0), Motion::WordForward),
            Pos::new(0, 8)
        );
        assert_eq!(
            run(&["foo.bar baz"], Pos::new(0, 0), Motion::WordForward),
            Pos::new(0, 3)
        );
        assert_eq!(
            run(&["foo.bar baz"], Pos::new(0, 0), Motion::BigWordForward),
            Pos::new(0, 8)
        );
    }
}
