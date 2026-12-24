use std::collections::BTreeMap;

use domain::ports::{EditorPlacement, EditorSpec};
use serde::Deserialize;

/// The user's `config.toml`. Every section is optional; missing values fall back to defaults.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: GeneralConfig,
    pub sessions: SessionsConfig,
    pub providers: BTreeMap<String, ProviderConfig>,
    pub notifications: NotificationsConfig,
    pub terminal: TerminalConfig,
    pub editor: EditorChoice,
    pub editors: BTreeMap<String, EditorConfig>,
    pub git_ui: GitUiConfig,
    pub launchers: BTreeMap<String, LauncherConfig>,
    pub forge: ForgeConfig,
    pub theme: ThemeConfig,
    pub keyboard_layout: KeyboardLayoutConfig,
    pub layout_keys: BTreeMap<String, LayoutKeysConfig>,
    pub keys: BTreeMap<String, BTreeMap<String, KeyBinding>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct GeneralConfig {
    pub default_provider: String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_provider: "claude".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct SessionsConfig {
    pub remote_control_on_create: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ProviderConfig {
    pub command: Option<String>,
    pub args: Vec<String>,
}

/// Switches the system keyboard layout: `english` for keys that are commands, back to
/// the layout you typed with whenever you type to the AI again.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct KeyboardLayoutConfig {
    pub enabled: bool,
    pub english: String,
    pub current_command: Vec<String>,
    pub select_command: Vec<String>,
}

impl Default for KeyboardLayoutConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            english: "com.apple.keylayout.ABC".into(),
            current_command: vec!["macism".into()],
            select_command: vec!["macism".into(), "{layout}".into()],
        }
    }
}

/// A keyboard layout whose keys act as the Latin keys at the same places:
/// the n-th character of `typed` stands for the n-th character of `latin`.
/// An ASCII character of `typed` stands for its Latin key only with ctrl or alt,
/// since without them it is the same character in the Latin layout.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutKeysConfig {
    pub typed: String,
    pub latin: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    pub enabled: bool,
    pub on_done: bool,
    pub on_question: bool,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            on_done: true,
            on_question: true,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalConfig {
    pub shell: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct EditorChoice {
    pub default: String,
}

impl Default for EditorChoice {
    fn default() -> Self {
        Self {
            default: "nvim".into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EditorConfig {
    pub command: Vec<String>,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub open_in: OpenIn,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OpenIn {
    #[default]
    Tab,
    Window,
    Embedded,
}

/// The git UI opened with `g`: a terminal program, lazygit by default.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct GitUiConfig {
    pub command: Vec<String>,
    pub open_in: OpenIn,
}

impl Default for GitUiConfig {
    fn default() -> Self {
        Self {
            command: vec!["lazygit".into(), "-p".into(), "{path}".into()],
            open_in: OpenIn::Embedded,
        }
    }
}

impl OpenIn {
    fn placement(self) -> EditorPlacement {
        match self {
            Self::Tab => EditorPlacement::Tab,
            Self::Window => EditorPlacement::Window,
            Self::Embedded => EditorPlacement::Embedded,
        }
    }
}

/// Commands that open a program in a new tab or window of a terminal emulator.
/// `{cmd}` expands to the program and its arguments, `{cwd}` to the project path.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LauncherConfig {
    pub tab: Vec<String>,
    pub window: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ForgeConfig {
    pub hosts: BTreeMap<String, ForgeKind>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ForgeKind {
    Github,
    Gitlab,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeConfig {
    pub active_border: String,
    pub inactive_border: String,
    pub selected_bg: String,
    pub in_progress: String,
    pub done: String,
    pub idle: String,
    pub older_session: String,
    pub needs_input: String,
    pub normal_cursor: String,
    pub selection: String,
    pub hint: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            active_border: "green".into(),
            inactive_border: "darkgray".into(),
            selected_bg: "#3b4252".into(),
            in_progress: "yellow".into(),
            done: "green".into(),
            idle: "darkgray".into(),
            older_session: "gray".into(),
            needs_input: "magenta".into(),
            normal_cursor: "yellow".into(),
            selection: "#4c566a".into(),
            hint: "#ebcb8b".into(),
        }
    }
}

/// One key (`"ctrl+space"`), a sequence (`"g g"`) or several alternatives.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum KeyBinding {
    One(String),
    Many(Vec<String>),
}

impl KeyBinding {
    pub fn alternatives(&self) -> Vec<&str> {
        match self {
            Self::One(key) => vec![key.as_str()],
            Self::Many(keys) => keys.iter().map(String::as_str).collect(),
        }
    }
}

impl Config {
    /// Configured editors merged over the built-in nvim and vscode entries.
    pub fn editor_specs(&self) -> Vec<EditorSpec> {
        let mut editors = builtin_editors();
        editors.extend(self.editors.clone());
        editors
            .into_iter()
            .map(|(name, editor)| EditorSpec {
                name,
                command: editor.command,
                terminal: editor.terminal,
                placement: editor.open_in.placement(),
            })
            .collect()
    }

    pub fn git_ui_spec(&self) -> EditorSpec {
        EditorSpec {
            name: self
                .git_ui
                .command
                .first()
                .cloned()
                .unwrap_or_else(|| "git UI".into()),
            command: self.git_ui.command.clone(),
            terminal: true,
            placement: self.git_ui.open_in.placement(),
        }
    }

    /// Configured layouts merged over the built-in Russian ЙЦУКЕН one.
    pub fn layout_keys(&self) -> BTreeMap<String, LayoutKeysConfig> {
        let mut layouts = builtin_layout_keys();
        layouts.extend(self.layout_keys.clone());
        layouts
    }

    pub fn provider(&self, id: &str) -> ProviderConfig {
        self.providers.get(id).cloned().unwrap_or_default()
    }
}

fn builtin_layout_keys() -> BTreeMap<String, LayoutKeysConfig> {
    BTreeMap::from([(
        "russian".to_string(),
        LayoutKeysConfig {
            typed: "йцукенгшщзхъфывапролджэячсмитьбюёЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮЁ.,\"№;:?"
                .into(),
            latin: "qwertyuiop[]asdfghjkl;'zxcvbnm,.`QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>~/?@#$^&"
                .into(),
        },
    )])
}

fn builtin_editors() -> BTreeMap<String, EditorConfig> {
    BTreeMap::from([
        (
            "nvim".to_string(),
            EditorConfig {
                command: vec!["nvim".into(), "{path}".into()],
                terminal: true,
                open_in: OpenIn::Tab,
            },
        ),
        (
            "vscode".to_string(),
            EditorConfig {
                command: vec!["code".into(), "{path}".into()],
                terminal: false,
                open_in: OpenIn::Window,
            },
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Config {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn empty_file_is_the_default_config() {
        assert_eq!(parse(""), Config::default());
    }

    #[test]
    fn unknown_keys_are_rejected_instead_of_ignored() {
        assert!(toml::from_str::<Config>("[sessions]\nremote_control = true").is_err());
        assert!(toml::from_str::<Config>("[unknown]").is_err());
    }

    #[test]
    fn user_editors_override_and_extend_the_built_in_ones() {
        let config = parse(
            r#"
            [editors.nvim]
            command = ["nvim", "-p", "{path}"]
            open_in = "embedded"
            terminal = true

            [editors.zed]
            command = ["zed", "{path}"]
            "#,
        );

        let specs = config.editor_specs();
        let names: Vec<_> = specs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["nvim", "vscode", "zed"]);
        assert_eq!(specs[0].command, ["nvim", "-p", "{path}"]);
        assert_eq!(specs[0].placement, EditorPlacement::Embedded);
        assert_eq!(specs[1].placement, EditorPlacement::Window);
        assert!(!specs[1].terminal);
        assert_eq!(specs[2].placement, EditorPlacement::Tab);
        assert!(!specs[2].terminal);
    }

    #[test]
    fn built_in_nvim_opens_in_a_terminal_tab() {
        let nvim = Config::default().editor_specs().remove(0);
        assert_eq!(nvim.name, "nvim");
        assert!(nvim.terminal);
        assert_eq!(nvim.placement, EditorPlacement::Tab);
        assert_eq!(nvim.command, ["nvim", "{path}"]);
    }

    #[test]
    fn git_ui_is_embedded_lazygit_unless_configured() {
        let lazygit = Config::default().git_ui_spec();
        assert_eq!(lazygit.name, "lazygit");
        assert_eq!(lazygit.command, ["lazygit", "-p", "{path}"]);
        assert_eq!(lazygit.placement, EditorPlacement::Embedded);
        assert!(lazygit.terminal);

        let gitui = parse("[git_ui]\ncommand = [\"gitui\", \"-d\", \"{path}\"]\nopen_in = \"tab\"")
            .git_ui_spec();
        assert_eq!(gitui.name, "gitui");
        assert_eq!(gitui.placement, EditorPlacement::Tab);
        assert_eq!(parse("[git_ui]\ncommand = []").git_ui_spec().name, "git UI");
    }

    #[test]
    fn provider_settings_fall_back_to_empty() {
        let config = parse("[providers.claude]\ncommand = \"/opt/claude\"\nargs = [\"--verbose\"]");

        assert_eq!(
            config.provider("claude").command.as_deref(),
            Some("/opt/claude")
        );
        assert_eq!(config.provider("claude").args, ["--verbose"]);
        assert_eq!(config.provider("other"), ProviderConfig::default());
    }

    #[test]
    fn key_bindings_accept_one_key_or_a_list() {
        let config = parse("[keys.projects]\nadd_project = \"n\"\ndelete_project = [\"d\", \"x\"]");
        let projects = &config.keys["projects"];

        assert_eq!(projects["add_project"].alternatives(), ["n"]);
        assert_eq!(projects["delete_project"].alternatives(), ["d", "x"]);
    }

    #[test]
    fn forge_hosts_map_to_kinds() {
        let config = parse("[forge]\nhosts = { \"git.corp\" = \"gitlab\" }");
        assert_eq!(config.forge.hosts["git.corp"], ForgeKind::Gitlab);
    }
}
