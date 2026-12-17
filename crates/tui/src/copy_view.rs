use domain::ProcessId;
use domain::ports::History;

use crate::app::Focus;
use crate::copy_mode::{CopyMode, Grid, Hint};
use crate::input::TextInput;
use crate::keymap::KeyChord;

/// Copy mode over a frozen snapshot of the history of the process shown in `pane`.
pub struct CopyView {
    pub pane: Focus,
    pub process: ProcessId,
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
    pub fn new(pane: Focus, process: ProcessId, history: History, height: usize) -> Self {
        let machine = CopyMode::new(Grid::from_history(&history), height);
        Self {
            pane,
            process,
            machine,
            history,
            pending: Vec::new(),
            counting: false,
            search: None,
            hints: None,
        }
    }
}
