use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

use app::config::LauncherConfig;
use domain::ports::{EditorLaunch, EditorLauncher, EditorPlacement, EditorSpec};
use domain::{CommandSpec, DomainError, Result};

use super::detector::{TerminalKind, detect};
use super::presets::preset;
use super::template::{TemplateContext, expand};

const DEFAULT_LAUNCHER: &str = "default";

/// Opens editors: GUI editors directly, terminal editors in a new tab or window
/// of the detected terminal, or embedded in lazyai when no launcher is known.
pub struct TerminalEditorLauncher {
    overrides: BTreeMap<String, LauncherConfig>,
    terminal: Option<TerminalKind>,
}

impl TerminalEditorLauncher {
    pub fn new(
        overrides: BTreeMap<String, LauncherConfig>,
        terminal: Option<TerminalKind>,
    ) -> Self {
        Self {
            overrides,
            terminal,
        }
    }

    pub fn from_env(overrides: BTreeMap<String, LauncherConfig>) -> Self {
        Self::new(overrides, detect(&|key: &str| std::env::var(key).ok()))
    }

    fn template(&self, placement: EditorPlacement) -> Option<Vec<String>> {
        let pick = |config: &LauncherConfig| {
            let list = match placement {
                EditorPlacement::Window => &config.window,
                _ => &config.tab,
            };
            (!list.is_empty()).then(|| list.clone())
        };
        let configured = self
            .terminal
            .and_then(|terminal| self.overrides.get(terminal.config_key()))
            .and_then(pick)
            .or_else(|| self.overrides.get(DEFAULT_LAUNCHER).and_then(pick));
        configured.or_else(|| self.terminal.map(|terminal| preset(terminal, placement)))
    }

    fn plan(&self, editor: &EditorSpec, project_path: &Path) -> Result<Plan> {
        let path = project_path.to_string_lossy();
        let argv: Vec<String> = editor
            .command
            .iter()
            .map(|arg| arg.replace("{path}", &path))
            .collect();
        if argv.is_empty() {
            return Err(DomainError::External(format!(
                "editor {} has an empty command",
                editor.name
            )));
        }
        if !editor.terminal {
            return Ok(Plan::Detached(argv));
        }
        if editor.placement == EditorPlacement::Embedded {
            return Ok(Plan::Embedded(argv));
        }
        Ok(match self.template(editor.placement) {
            Some(template) => Plan::Detached(expand(
                &template,
                &TemplateContext {
                    cmd: argv,
                    cwd: path.into_owned(),
                },
            )),
            None => Plan::Embedded(argv),
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Detached(Vec<String>),
    Embedded(Vec<String>),
}

impl EditorLauncher for TerminalEditorLauncher {
    fn launch(&self, editor: &EditorSpec, project_path: &Path) -> Result<EditorLaunch> {
        match self.plan(editor, project_path)? {
            Plan::Embedded(argv) => Ok(EditorLaunch::Embedded(
                CommandSpec::new(&argv[0])
                    .args(argv[1..].iter().cloned())
                    .cwd(project_path),
            )),
            Plan::Detached(argv) => {
                spawn_detached(&argv, project_path)?;
                Ok(EditorLaunch::Detached)
            }
        }
    }
}

fn spawn_detached(argv: &[String], cwd: &Path) -> Result<()> {
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| DomainError::io(format!("starting {}", argv[0]), err))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(terminal: bool, placement: EditorPlacement) -> EditorSpec {
        EditorSpec {
            name: "nvim".into(),
            command: vec!["nvim".into(), "{path}".into()],
            terminal,
            placement,
        }
    }

    fn plan(launcher: &TerminalEditorLauncher, editor: &EditorSpec) -> Plan {
        launcher.plan(editor, Path::new("/w")).unwrap()
    }

    #[test]
    fn gui_editor_runs_directly() {
        let launcher = TerminalEditorLauncher::new(BTreeMap::new(), Some(TerminalKind::Tmux));
        assert_eq!(
            plan(&launcher, &editor(false, EditorPlacement::Window)),
            Plan::Detached(vec!["nvim".into(), "/w".into()])
        );
    }

    #[test]
    fn terminal_editor_uses_the_detected_terminal_preset() {
        let launcher = TerminalEditorLauncher::new(BTreeMap::new(), Some(TerminalKind::Tmux));
        assert_eq!(
            plan(&launcher, &editor(true, EditorPlacement::Tab)),
            Plan::Detached(
                ["tmux", "new-window", "-c", "/w", "nvim", "/w"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[test]
    fn config_override_beats_preset_and_default_covers_unknown_terminals() {
        let overrides = BTreeMap::from([
            (
                "tmux".to_string(),
                LauncherConfig {
                    tab: vec!["mytab".into(), "{cmd}".into()],
                    window: Vec::new(),
                },
            ),
            (
                "default".to_string(),
                LauncherConfig {
                    tab: vec!["fallback".into(), "{cmd}".into()],
                    window: Vec::new(),
                },
            ),
        ]);
        let tmux = TerminalEditorLauncher::new(overrides.clone(), Some(TerminalKind::Tmux));
        assert_eq!(
            plan(&tmux, &editor(true, EditorPlacement::Tab)),
            Plan::Detached(["mytab", "nvim", "/w"].map(String::from).to_vec())
        );
        let unknown = TerminalEditorLauncher::new(overrides, None);
        assert_eq!(
            plan(&unknown, &editor(true, EditorPlacement::Tab)),
            Plan::Detached(["fallback", "nvim", "/w"].map(String::from).to_vec())
        );
    }

    #[test]
    fn embedded_when_asked_or_when_no_launcher_is_known() {
        let tmux = TerminalEditorLauncher::new(BTreeMap::new(), Some(TerminalKind::Tmux));
        let unknown = TerminalEditorLauncher::new(BTreeMap::new(), None);
        let expected = Plan::Embedded(vec!["nvim".into(), "/w".into()]);
        assert_eq!(
            plan(&tmux, &editor(true, EditorPlacement::Embedded)),
            expected
        );
        assert_eq!(
            plan(&unknown, &editor(true, EditorPlacement::Tab)),
            expected
        );
    }

    #[test]
    fn window_placement_uses_the_window_template() {
        let overrides = BTreeMap::from([(
            "tmux".to_string(),
            LauncherConfig {
                tab: vec!["tab-cmd".into(), "{cmd}".into()],
                window: vec!["window-cmd".into(), "{cmd}".into()],
            },
        )]);
        let launcher = TerminalEditorLauncher::new(overrides, Some(TerminalKind::Tmux));

        let window = plan(&launcher, &editor(true, EditorPlacement::Window));
        let tab = plan(&launcher, &editor(true, EditorPlacement::Tab));

        assert_eq!(
            window,
            Plan::Detached(vec!["window-cmd".into(), "nvim".into(), "/w".into()])
        );
        assert_eq!(
            tab,
            Plan::Detached(vec!["tab-cmd".into(), "nvim".into(), "/w".into()])
        );
    }

    #[test]
    fn missing_program_is_reported() {
        let error =
            spawn_detached(&["/nonexistent/editor".to_string()], Path::new("/")).unwrap_err();
        assert!(error.to_string().contains("/nonexistent/editor"));
    }
}
