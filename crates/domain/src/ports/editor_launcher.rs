use std::path::Path;

use crate::{CommandSpec, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorPlacement {
    #[default]
    Tab,
    Window,
    Embedded,
}

/// An editor the user configured. `command` holds `{path}` placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorSpec {
    pub name: String,
    pub command: Vec<String>,
    pub terminal: bool,
    pub placement: EditorPlacement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorLaunch {
    Detached,
    Embedded(CommandSpec),
}

pub trait EditorLauncher: Send + Sync {
    fn launch(&self, editor: &EditorSpec, project_path: &Path) -> Result<EditorLaunch>;
}
