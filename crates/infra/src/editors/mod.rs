mod detector;
mod launcher;
mod presets;
mod template;

pub use detector::{TerminalKind, detect};
pub use launcher::TerminalEditorLauncher;
pub use template::{TemplateContext, expand};
