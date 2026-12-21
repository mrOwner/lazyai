use domain::ProcessId;
use domain::ports::History;

use crate::app::Focus;
use crate::input::TextInput;
use crate::keymap::{KeyChord, KeyLayout};
use crate::normal_mode::{Grid, Hint, JumpTarget, LABELS, NormalMode};

/// Normal mode over a frozen snapshot of the history of the process shown in `pane`.
pub struct NormalView {
    pub pane: Focus,
    pub process: ProcessId,
    pub machine: NormalMode,
    pub history: History,
    pub pending: Vec<KeyChord>,
    pub layout: KeyLayout,
    pub counting: bool,
    pub search: Option<SearchPrompt>,
    pub hints: Option<HintPicker>,
    pub jump: Option<JumpPicker>,
    pub leaves_at_bottom: bool,
}

pub struct SearchPrompt {
    pub input: TextInput,
    pub forward: bool,
}

pub struct JumpPicker {
    pub input: TextInput,
    pub targets: Vec<JumpTarget>,
}

impl JumpPicker {
    /// Labels are shown in the layout the text is typed in.
    pub fn label_layout(&self) -> KeyLayout {
        KeyLayout::of_text(self.input.text())
    }
}

pub struct HintPicker {
    pub hints: Vec<Hint>,
    pub typed: String,
}

impl NormalView {
    /// Label letters in the layout of the last command key.
    pub fn label_alphabet(&self) -> Vec<char> {
        LABELS.chars().map(|c| self.layout.localize(c)).collect()
    }

    pub fn new(pane: Focus, process: ProcessId, history: History, height: usize) -> Self {
        let machine = NormalMode::new(Grid::from_history(&history), height);
        Self {
            pane,
            process,
            machine,
            history,
            pending: Vec::new(),
            layout: KeyLayout::Latin,
            counting: false,
            search: None,
            hints: None,
            jump: None,
            leaves_at_bottom: false,
        }
    }
}
