use app::services::Candidates;
use domain::{ProjectId, Session};

use crate::input::TextInput;
use crate::keymap::Context;

#[derive(Debug, Clone)]
pub enum Popup {
    AddProject(AddProject),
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

#[derive(Debug, Clone)]
pub struct AddProject {
    pub input: TextInput,
    pub recent: Vec<String>,
    pub candidates: Candidates,
    pub selected: Option<usize>,
}
