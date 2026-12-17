use domain::ports::History;

use crate::copy_mode::{CopyMode, Grid, Hint};
use crate::input::TextInput;
use crate::keymap::KeyChord;

/// Copy mode over a frozen snapshot of the session's history.
pub struct CopyView {
    pub machine: CopyMode,
    pub history: History,
    pub pending: Vec<KeyChord>,
    pub counting: bool,
    pub search: Option<SearchPrompt>,
    pub hints: Option<HintPicker>,
}

pub struct SearchPrompt {
    pub input: TextInput,
    pub forward: bool,
}

pub struct HintPicker {
    pub hints: Vec<Hint>,
    pub typed: String,
}

impl CopyView {
    pub fn new(history: History, height: usize) -> Self {
        let machine = CopyMode::new(Grid::from_history(&history), height);
        Self {
            machine,
            history,
            pending: Vec::new(),
            counting: false,
            search: None,
            hints: None,
        }
    }
}
