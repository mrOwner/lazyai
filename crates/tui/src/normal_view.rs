use domain::ProcessId;
use domain::ports::History;

use crate::app::Focus;
use crate::input::TextInput;
use crate::keymap::KeyChord;
use crate::normal_mode::{Grid, Hint, JumpTarget, NormalMode};

/// Normal mode over a frozen snapshot of the history of the process shown in `pane`.
pub struct NormalView {
    pub pane: Focus,
    pub process: ProcessId,
    pub machine: NormalMode,
    pub history: History,
    pub pending: Vec<KeyChord>,
    pub counting: bool,
    pub search: Option<SearchPrompt>,
    pub hints: Option<HintPicker>,
    pub jump: Option<JumpPicker>,
}

pub struct SearchPrompt {
    pub input: TextInput,
    pub forward: bool,
}

pub struct JumpPicker {
    pub input: TextInput,
    pub targets: Vec<JumpTarget>,
}

pub struct HintPicker {
    pub hints: Vec<Hint>,
    pub typed: String,
}

impl NormalView {
    pub fn new(pane: Focus, process: ProcessId, history: History, height: usize) -> Self {
        let machine = NormalMode::new(Grid::from_history(&history), height);
        Self {
            pane,
            process,
            machine,
            history,
            pending: Vec::new(),
            counting: false,
            search: None,
            hints: None,
            jump: None,
        }
    }
}
