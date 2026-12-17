use crate::copy_mode::motion::{CharClass, class_of};
use crate::copy_mode::{Grid, Pos, Selection, SelectionKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Word,
    BigWord,
    AnyQuote,
    DoubleQuote,
    SingleQuote,
    Backtick,
    Paren,
    Bracket,
    Brace,
    Angle,
    Paragraph,
    CodeBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    Inner,
    Around,
}

const BORDERS: [char; 6] = ['│', '┃', '▏', '▎', '▍', '▌'];

pub fn select(grid: &Grid, pos: Pos, kind: ObjectKind, scope: Scope) -> Option<Selection> {
    match kind {
        ObjectKind::Word => word(grid, pos, scope, false),
        ObjectKind::BigWord => word(grid, pos, scope, true),
        ObjectKind::AnyQuote => any_quote(grid, pos, scope),
        ObjectKind::DoubleQuote => quote(grid, pos, '"', scope),
        ObjectKind::SingleQuote => quote(grid, pos, '\'', scope),
        ObjectKind::Backtick => quote(grid, pos, '`', scope),
        ObjectKind::Paren => bracket(grid, pos, '(', ')', scope),
        ObjectKind::Bracket => bracket(grid, pos, '[', ']', scope),
        ObjectKind::Brace => bracket(grid, pos, '{', '}', scope),
        ObjectKind::Angle => bracket(grid, pos, '<', '>', scope),
        ObjectKind::Paragraph => paragraph(grid, pos, scope),
        ObjectKind::CodeBlock => code_block(grid, pos, scope),
    }
}

fn char_selection(row: usize, start: usize, end: usize) -> Selection {
    Selection::new(
        Pos::new(row, start),
        Pos::new(row, end),
        SelectionKind::Char,
    )
}

fn word(grid: &Grid, pos: Pos, scope: Scope, big: bool) -> Option<Selection> {
    let len = grid.row_len(pos.row);
    if pos.col >= len {
        return None;
    }
    let class = class_of(grid, pos, big);
    let same = |col: usize| class_of(grid, Pos::new(pos.row, col), big) == class;
    let mut start = pos.col;
    while start > 0 && same(start - 1) {
        start -= 1;
    }
    let mut end = pos.col;
    while end + 1 < len && same(end + 1) {
        end += 1;
    }
    if scope == Scope::Around && class != CharClass::Blank {
        let blank = |col: usize| class_of(grid, Pos::new(pos.row, col), big) == CharClass::Blank;
        let mut trailing = end;
        while trailing + 1 < len && blank(trailing + 1) {
            trailing += 1;
        }
        if trailing > end {
            end = trailing;
        } else {
            while start > 0 && blank(start - 1) {
                start -= 1;
            }
        }
    }
    Some(char_selection(pos.row, start, end))
}

fn quote_pairs(grid: &Grid, row: usize, quote: char) -> Vec<(usize, usize)> {
    let cols: Vec<usize> = (0..grid.row_len(row))
        .filter(|&col| {
            grid.char_at(Pos::new(row, col)) == quote
                && (col == 0 || grid.char_at(Pos::new(row, col - 1)) != '\\')
        })
        .collect();
    let (pairs, _) = cols.as_chunks::<2>();
    pairs.iter().map(|&[open, close]| (open, close)).collect()
}

fn pick_pair(pairs: &[(usize, usize)], col: usize) -> Option<(usize, usize)> {
    pairs
        .iter()
        .copied()
        .filter(|&(open, close)| open <= col && col <= close)
        .min_by_key(|&(open, close)| close - open)
        .or_else(|| pairs.iter().copied().find(|&(open, _)| open > col))
}

fn quote_selection(row: usize, (open, close): (usize, usize), scope: Scope) -> Option<Selection> {
    match scope {
        Scope::Around => Some(char_selection(row, open, close)),
        Scope::Inner if close > open + 1 => Some(char_selection(row, open + 1, close - 1)),
        Scope::Inner => None,
    }
}

fn quote(grid: &Grid, pos: Pos, quote: char, scope: Scope) -> Option<Selection> {
    let pair = pick_pair(&quote_pairs(grid, pos.row, quote), pos.col)?;
    quote_selection(pos.row, pair, scope)
}

fn any_quote(grid: &Grid, pos: Pos, scope: Scope) -> Option<Selection> {
    let pairs: Vec<(usize, usize)> = ['"', '\'', '`']
        .iter()
        .flat_map(|&q| quote_pairs(grid, pos.row, q))
        .collect();
    let containing = pairs
        .iter()
        .copied()
        .filter(|&(open, close)| open <= pos.col && pos.col <= close)
        .min_by_key(|&(open, close)| close - open);
    let pair = containing.or_else(|| {
        pairs
            .iter()
            .copied()
            .filter(|&(open, _)| open > pos.col)
            .min_by_key(|&(open, _)| open)
    })?;
    quote_selection(pos.row, pair, scope)
}

fn bracket(grid: &Grid, pos: Pos, open: char, close: char, scope: Scope) -> Option<Selection> {
    let open_pos = if grid.char_at(pos) == open {
        pos
    } else {
        let mut depth = 0usize;
        let mut cursor = if grid.char_at(pos) == close {
            grid.prev_pos(pos)?
        } else {
            pos
        };
        loop {
            let ch = grid.char_at(cursor);
            if ch == close {
                depth += 1;
            } else if ch == open {
                if depth == 0 {
                    break cursor;
                }
                depth -= 1;
            }
            cursor = grid.prev_pos(cursor)?;
        }
    };
    let mut depth = 0usize;
    let mut cursor = open_pos;
    let close_pos = loop {
        cursor = grid.next_pos(cursor)?;
        let ch = grid.char_at(cursor);
        if ch == open {
            depth += 1;
        } else if ch == close {
            if depth == 0 {
                break cursor;
            }
            depth -= 1;
        }
    };
    match scope {
        Scope::Around => Some(Selection::new(open_pos, close_pos, SelectionKind::Char)),
        Scope::Inner => {
            let start = grid.next_pos(open_pos)?;
            let end = grid.prev_pos(close_pos)?;
            (start <= end).then(|| Selection::new(start, end, SelectionKind::Char))
        }
    }
}

fn expand_rows(grid: &Grid, row: usize, belongs: impl Fn(usize) -> bool) -> (usize, usize) {
    let mut top = row;
    while top > 0 && belongs(top - 1) {
        top -= 1;
    }
    let mut bottom = row;
    while bottom < grid.last_row() && belongs(bottom + 1) {
        bottom += 1;
    }
    (top, bottom)
}

fn line_selection(top: usize, bottom: usize) -> Selection {
    Selection::new(Pos::new(top, 0), Pos::new(bottom, 0), SelectionKind::Line)
}

fn paragraph(grid: &Grid, pos: Pos, scope: Scope) -> Option<Selection> {
    if pos.row >= grid.row_count() {
        return None;
    }
    let blank = grid.is_blank(pos.row);
    let (top, mut bottom) = expand_rows(grid, pos.row, |row| grid.is_blank(row) == blank);
    if scope == Scope::Around && !blank {
        while bottom < grid.last_row() && grid.is_blank(bottom + 1) {
            bottom += 1;
        }
    }
    Some(line_selection(top, bottom))
}

fn code_block(grid: &Grid, pos: Pos, scope: Scope) -> Option<Selection> {
    if pos.row >= grid.row_count() {
        return None;
    }
    if let Some(fence) = fence_around(grid, pos.row) {
        return fenced_block(fence, scope);
    }
    bordered_block(grid, pos.row, scope).or_else(|| indented_block(grid, pos.row, scope))
}

fn is_fence(grid: &Grid, row: usize) -> bool {
    grid.line_text(row).trim_start().starts_with("```")
}

fn fence_around(grid: &Grid, row: usize) -> Option<(usize, usize)> {
    let fences: Vec<usize> = (0..grid.row_count())
        .filter(|&r| is_fence(grid, r))
        .collect();
    let (pairs, _) = fences.as_chunks::<2>();
    pairs
        .iter()
        .find(|&&[open, close]| open <= row && row <= close)
        .map(|&[open, close]| (open, close))
}

fn fenced_block((open, close): (usize, usize), scope: Scope) -> Option<Selection> {
    match scope {
        Scope::Around => Some(line_selection(open, close)),
        Scope::Inner if close > open + 1 => Some(line_selection(open + 1, close - 1)),
        Scope::Inner => None,
    }
}

fn border_at(grid: &Grid, row: usize) -> Option<(usize, char)> {
    let col = grid.indentation(row);
    let ch = grid.char_at(Pos::new(row, col));
    (!grid.is_blank(row) && BORDERS.contains(&ch)).then_some((col, ch))
}

fn bordered_block(grid: &Grid, row: usize, scope: Scope) -> Option<Selection> {
    let (col, border) = border_at(grid, row)?;
    let (top, bottom) = expand_rows(grid, row, |r| border_at(grid, r) == Some((col, border)));
    match scope {
        Scope::Around => Some(line_selection(top, bottom)),
        Scope::Inner => {
            let content = col + 1 + usize::from(grid.char_at(Pos::new(row, col + 1)) == ' ');
            Some(block_to_row_ends(grid, top, bottom, content))
        }
    }
}

fn indented_block(grid: &Grid, row: usize, scope: Scope) -> Option<Selection> {
    if grid.is_blank(row) {
        return None;
    }
    let indent = grid.indentation(row);
    if indent == 0 {
        return paragraph(grid, Pos::new(row, 0), Scope::Inner);
    }
    let (mut top, mut bottom) = expand_rows(grid, row, |r| {
        grid.is_blank(r) || grid.indentation(r) >= indent
    });
    while grid.is_blank(top) {
        top += 1;
    }
    while grid.is_blank(bottom) {
        bottom -= 1;
    }
    match scope {
        Scope::Around => Some(line_selection(top, bottom)),
        Scope::Inner => Some(block_to_row_ends(grid, top, bottom, indent)),
    }
}

fn block_to_row_ends(grid: &Grid, top: usize, bottom: usize, col: usize) -> Selection {
    let right = (top..=bottom)
        .map(|r| grid.row_len(r))
        .max()
        .unwrap_or(0)
        .saturating_sub(1)
        .max(col);
    Selection::new(
        Pos::new(top, col),
        Pos::new(bottom, right),
        SelectionKind::Block,
    )
}

#[cfg(test)]
#[path = "text_object_tests.rs"]
mod tests;
