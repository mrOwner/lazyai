use std::process::{Command, Stdio};

use domain::ports::KeyboardLayout;
use domain::{DomainError, Result};

const LAYOUT: &str = "{layout}";

/// Reads and selects the keyboard layout with external commands, such as
/// `macism` on macOS or `xkb-switch` on X11. `{layout}` in `select` is the layout id.
pub struct CommandKeyboardLayout {
    current: Vec<String>,
    select: Vec<String>,
}

impl CommandKeyboardLayout {
    pub fn new(current: Vec<String>, select: Vec<String>) -> Self {
        Self { current, select }
    }
}

impl KeyboardLayout for CommandKeyboardLayout {
    fn current(&self) -> Result<String> {
        run(&self.current)
    }

    fn select(&self, id: &str) -> Result<()> {
        let argv: Vec<String> = self.select.iter().map(|a| a.replace(LAYOUT, id)).collect();
        run(&argv).map(drop)
    }
}

fn run(argv: &[String]) -> Result<String> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| DomainError::External("keyboard_layout: empty command".into()))?;
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| DomainError::io(format!("keyboard_layout: running {program}"), err))?;
    if !output.status.success() {
        return Err(DomainError::External(format!(
            "keyboard_layout: {program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, extra: &[&str]) -> Vec<String> {
        ["/bin/sh", "-c", script, "sh"]
            .iter()
            .chain(extra)
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn selected_layout_is_passed_as_one_argument_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout");
        let file = file.to_str().unwrap();
        let layout = CommandKeyboardLayout::new(
            sh(&format!("cat '{file}'"), &[]),
            sh(&format!("printf '%s' \"$1\" > '{file}'"), &["{layout}"]),
        );

        layout.select("com.apple.keylayout.Russian; rm x").unwrap();

        assert_eq!(
            layout.current().unwrap(),
            "com.apple.keylayout.Russian; rm x"
        );
    }

    #[test]
    fn failing_missing_or_empty_commands_are_errors() {
        let failing = CommandKeyboardLayout::new(sh("echo nope >&2; exit 3", &[]), vec![]);
        assert!(failing.current().unwrap_err().to_string().contains("nope"));
        assert!(failing.select("en").is_err());
        let missing = CommandKeyboardLayout::new(vec!["/nonexistent/macism".into()], vec![]);
        assert!(missing.current().is_err());
    }
}
