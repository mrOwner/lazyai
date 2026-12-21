use crate::{Cell, CommandSpec, ProcessId, Result, Screen, TermSize};

/// Runs programs in pseudo terminals and keeps their screens.
pub trait ProcessHost: Send + Sync {
    fn spawn(&self, spec: &CommandSpec, size: TermSize) -> Result<ProcessId>;
    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<()>;
    fn resize(&self, id: ProcessId, size: TermSize) -> Result<()>;
    fn kill(&self, id: ProcessId) -> Result<()>;
    fn is_running(&self, id: ProcessId) -> bool;
    fn screen(&self, id: ProcessId) -> Option<Screen>;
    /// The screen scrolled `lines` up into the scrollback, at most as far as
    /// the scrollback goes. The cursor moves with the text and is `None` once
    /// it falls below the visible rows.
    fn scrolled_screen(&self, id: ProcessId, lines: usize) -> Option<Screen>;
    fn history(&self, id: ProcessId) -> Option<History>;
    fn input_modes(&self, id: ProcessId) -> InputModes;
}

/// Scrollback followed by the visible screen; `screen_start` is the index of
/// the first visible row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub rows: Vec<Vec<Cell>>,
    pub screen_start: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputModes {
    pub application_cursor: bool,
    pub bracketed_paste: bool,
}
