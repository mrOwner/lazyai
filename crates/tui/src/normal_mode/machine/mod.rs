use crate::normal_mode::{
    Direction, Grid, MatchStep, Motion, ObjectKind, Pos, Scope, Search, Selection, SelectionKind,
    Viewport, apply_motion, find_next, select_object, target_at,
};

mod search_jumps;
mod visual;

const MAX_COUNT: usize = 99_999;

/// One semantic key press in normal mode, as produced by the keymap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Token {
    Motion(Motion),
    Count(u8),
    Yank,
    YankLine,
    Quote,
    Inner,
    Around,
    Object(ObjectKind),
    VisualChar,
    VisualLine,
    VisualBlock,
    SearchForward,
    SearchBackward,
    NextMatch,
    PrevMatch,
    Hint,
    Jump,
    Open,
    Cancel,
    ExitToInsert,
    FocusLeft,
}

/// What the caller must do after a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Yank(String),
    Quote(String),
    StartSearch { direction: Direction },
    StartHints,
    StartJump,
    Open(Option<String>),
    ExitToInsert,
    FocusLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Yank,
    Quote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Visual {
        kind: SelectionKind,
        anchor: Pos,
    },
    VisualObject {
        kind: SelectionKind,
        anchor: Pos,
        scope: Scope,
    },
    PendingOperator(Operator),
    PendingObject(Operator, Scope),
}

/// Vim grammar over a frozen [`Grid`]: `[count] motion`, `y{motion}`, `yy`,
/// `y{i|a}{object}`, `>` as a quoting operator, and visual modes.
#[derive(Debug, Clone)]
pub struct NormalMode {
    grid: Grid,
    cursor: Pos,
    viewport: Viewport,
    mode: Mode,
    count: Option<usize>,
    last_search: Option<Search>,
}

impl NormalMode {
    pub fn new(grid: Grid, viewport_height: usize) -> Self {
        let row = grid.last_non_blank_row();
        let cursor = Pos::new(row, grid.indentation(row));
        let viewport = Viewport {
            top: bottom_top(&grid, viewport_height),
            height: viewport_height,
        };
        Self {
            grid,
            cursor,
            viewport,
            mode: Mode::Normal,
            count: None,
            last_search: None,
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn cursor(&self) -> Pos {
        self.cursor
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Scrolls the view `lines` rows (negative is up), no further down than
    /// where the last text sits at the bottom; the cursor stays in view.
    pub fn scroll(&mut self, lines: isize) {
        let lowest = bottom_top(&self.grid, self.viewport.height);
        self.viewport.top = self.viewport.top.saturating_add_signed(lines).min(lowest);
        let last_row = self.grid.row_count().saturating_sub(1);
        let row = self.cursor.row.clamp(
            self.viewport.top,
            (self.viewport.bottom() - 1).min(last_row),
        );
        if row != self.cursor.row {
            self.cursor = Pos::new(row, self.grid.indentation(row));
        }
    }

    /// True when the last text is at the bottom of the view or above it.
    pub fn at_bottom(&self) -> bool {
        self.viewport.top >= bottom_top(&self.grid, self.viewport.height)
    }

    pub fn search(&self) -> Option<&Search> {
        self.last_search.as_ref()
    }

    pub fn resize(&mut self, height: usize) {
        self.viewport.height = height;
        self.viewport.scroll_to_contain(self.cursor);
    }

    /// The visual selection, if a visual mode is active.
    pub fn selection(&self) -> Option<Selection> {
        match self.mode {
            Mode::Visual { kind, anchor } | Mode::VisualObject { kind, anchor, .. } => {
                Some(Selection::new(anchor, self.cursor, kind))
            }
            _ => None,
        }
    }

    /// True when `i`/`a` mean inner/around rather than leaving normal mode:
    /// an operator is pending or a visual mode is active.
    pub fn awaiting_object(&self) -> bool {
        matches!(self.mode, Mode::PendingOperator(_) | Mode::Visual { .. })
    }

    /// True right after `i`/`a`: the next key names a text object.
    pub fn awaiting_object_kind(&self) -> bool {
        matches!(
            self.mode,
            Mode::PendingObject(..) | Mode::VisualObject { .. }
        )
    }

    pub fn status_line(&self) -> String {
        let count = self.count.map(|c| c.to_string()).unwrap_or_default();
        let op = |op: Operator| match op {
            Operator::Yank => "y",
            Operator::Quote => ">",
        };
        let scope = |scope: Scope| match scope {
            Scope::Inner => "i",
            Scope::Around => "a",
        };
        let visual = |kind: SelectionKind| match kind {
            SelectionKind::Char => "-- VISUAL --",
            SelectionKind::Line => "-- VISUAL LINE --",
            SelectionKind::Block => "-- VISUAL BLOCK --",
        };
        match self.mode {
            Mode::Normal => format!("-- NORMAL -- {count}").trim_end().to_string(),
            Mode::Visual { kind, .. } => format!("{} {count}", visual(kind)).trim_end().to_string(),
            Mode::VisualObject { kind, scope: s, .. } => format!("{} {}", visual(kind), scope(s)),
            Mode::PendingOperator(o) => format!("{count}{}", op(o)),
            Mode::PendingObject(o, s) => format!("{count}{}{}", op(o), scope(s)),
        }
    }

    /// Stores the search and jumps to its next match. Returns whether one exists.
    pub fn set_search(&mut self, search: Search) -> bool {
        self.last_search = Some(search);
        self.jump_to_match(MatchStep::Next)
    }

    pub fn feed(&mut self, token: Token) -> Effect {
        match self.mode {
            Mode::Normal => self.feed_normal(token),
            Mode::Visual { kind, anchor } => self.feed_visual(token, kind, anchor),
            Mode::VisualObject {
                kind,
                anchor,
                scope,
            } => self.feed_visual_object(token, kind, anchor, scope),
            Mode::PendingOperator(op) => self.feed_operator(token, op),
            Mode::PendingObject(op, scope) => self.feed_object(token, op, scope),
        }
    }

    fn feed_normal(&mut self, token: Token) -> Effect {
        match token {
            Token::Count(0) if self.count.is_none() => self.move_by(Motion::LineStart),
            Token::Count(digit) => {
                self.push_digit(digit);
                return Effect::None;
            }
            Token::Motion(motion) => self.move_by(motion),
            Token::Yank => self.mode = Mode::PendingOperator(Operator::Yank),
            Token::Quote => self.mode = Mode::PendingOperator(Operator::Quote),
            Token::YankLine => return self.yank_lines(Operator::Yank),
            Token::VisualChar => self.start_visual(SelectionKind::Char),
            Token::VisualLine => self.start_visual(SelectionKind::Line),
            Token::VisualBlock => self.start_visual(SelectionKind::Block),
            Token::SearchForward => return self.start_search(Direction::Forward),
            Token::SearchBackward => return self.start_search(Direction::Backward),
            Token::NextMatch => self.repeat_match(MatchStep::Next),
            Token::PrevMatch => self.repeat_match(MatchStep::Previous),
            Token::Hint => return self.finish(Effect::StartHints),
            Token::Jump => return self.start_jump(),
            Token::Open => return self.finish(Effect::Open(target_at(&self.grid, self.cursor))),
            Token::Cancel | Token::ExitToInsert => return self.finish(Effect::ExitToInsert),
            Token::FocusLeft => return self.finish(Effect::FocusLeft),
            Token::Inner | Token::Around | Token::Object(_) => {}
        }
        if !matches!(self.mode, Mode::PendingOperator(_)) {
            self.count = None;
        }
        Effect::None
    }

    fn feed_operator(&mut self, token: Token, op: Operator) -> Effect {
        match token {
            Token::Count(digit) => {
                self.push_digit(digit);
                Effect::None
            }
            Token::Yank if op == Operator::Yank => self.yank_lines(op),
            Token::Quote if op == Operator::Quote => self.yank_lines(op),
            Token::Inner => {
                self.mode = Mode::PendingObject(op, Scope::Inner);
                Effect::None
            }
            Token::Around => {
                self.mode = Mode::PendingObject(op, Scope::Around);
                Effect::None
            }
            Token::Motion(motion) => {
                let target = self.target_of(motion);
                match self.motion_selection(motion, target) {
                    Some(selection) => self.operate(op, selection),
                    None => self.finish(Effect::None),
                }
            }
            _ => self.finish(Effect::None),
        }
    }

    fn feed_object(&mut self, token: Token, op: Operator, scope: Scope) -> Effect {
        match token {
            Token::Object(kind) => match select_object(&self.grid, self.cursor, kind, scope) {
                Some(selection) => self.operate(op, selection),
                None => self.finish(Effect::None),
            },
            _ => self.finish(Effect::None),
        }
    }

    fn push_digit(&mut self, digit: u8) {
        let current = self.count.unwrap_or(0);
        self.count = Some((current * 10 + usize::from(digit)).min(MAX_COUNT));
    }

    fn take_count(&mut self) -> usize {
        self.count.take().unwrap_or(1).max(1)
    }

    fn target_of(&mut self, motion: Motion) -> Pos {
        let repeats = if matches!(motion, Motion::Top | Motion::Bottom) {
            self.count = None;
            1
        } else {
            self.take_count()
        };
        (0..repeats).fold(self.cursor, |pos, _| {
            apply_motion(&self.grid, pos, motion, self.viewport)
        })
    }

    fn move_by(&mut self, motion: Motion) {
        let target = self.target_of(motion);
        self.set_cursor(target);
    }

    fn set_cursor(&mut self, pos: Pos) {
        self.cursor = pos;
        self.viewport.scroll_to_contain(pos);
    }

    fn motion_selection(&self, motion: Motion, target: Pos) -> Option<Selection> {
        if motion.is_linewise() {
            return Some(Selection::new(self.cursor, target, SelectionKind::Line));
        }
        let (start, end) = (self.cursor.min(target), self.cursor.max(target));
        let hit_end = end == target && self.grid.next_pos(target).is_none();
        if motion.is_inclusive() || hit_end {
            return Some(Selection::new(start, end, SelectionKind::Char));
        }
        if start == end {
            return None;
        }
        let end = if end.row > start.row && end.col <= self.grid.indentation(end.row) {
            Pos::new(
                end.row - 1,
                self.grid.row_len(end.row - 1).saturating_sub(1),
            )
        } else {
            Pos::new(end.row, end.col - 1)
        };
        Some(Selection::new(start, end.max(start), SelectionKind::Char))
    }

    fn yank_lines(&mut self, op: Operator) -> Effect {
        let count = self.take_count();
        let last = self
            .cursor
            .row
            .saturating_add(count - 1)
            .min(self.grid.last_row());
        let selection = Selection::new(self.cursor, Pos::new(last, 0), SelectionKind::Line);
        self.operate(op, selection)
    }

    fn operate(&mut self, op: Operator, selection: Selection) -> Effect {
        let text = selection.text(&self.grid);
        let cursor = match selection.kind {
            SelectionKind::Line => Pos::new(selection.start.row, self.cursor.col),
            SelectionKind::Char | SelectionKind::Block => selection.start,
        };
        self.set_cursor(cursor);
        self.finish(match op {
            Operator::Yank => Effect::Yank(text),
            Operator::Quote => Effect::Quote(text),
        })
    }

    fn finish(&mut self, effect: Effect) -> Effect {
        self.mode = Mode::Normal;
        self.count = None;
        effect
    }
}

#[cfg(test)]
mod tests;

fn bottom_top(grid: &Grid, height: usize) -> usize {
    (grid.last_non_blank_row() + 1).saturating_sub(height.max(1))
}
