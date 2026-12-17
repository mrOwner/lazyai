use domain::{ProjectId, Session};

use crate::input::TextInput;
use crate::keymap::Context;

#[derive(Debug, Clone)]
pub enum Popup {
    AddProject {
        input: TextInput,
        completions: Vec<String>,
        selected: Option<usize>,
    },
    Confirm {
        title: String,
        message: String,
        on_yes: Confirmed,
    },
    ChooseEditor {
        names: Vec<String>,
        selected: usize,
    },
    Help {
        context: Context,
        scroll: u16,
    },
}

#[derive(Debug, Clone)]
pub enum Confirmed {
    DeleteProject(ProjectId),
    DeleteSession(Session),
    Quit,
}
