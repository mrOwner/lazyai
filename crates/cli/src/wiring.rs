use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use anyhow::{Context, anyhow};
use app::ProviderRegistry;
use app::config::{Config, KeyboardLayoutConfig};
use app::services::{
    EditorService, LayoutService, NotificationService, ProjectService, SessionService,
    ShellService, StatusTracker,
};
use domain::ProviderId;
use domain::ports::{HookBridge, ProcessHost, UrlOpener};
use infra::clipboard::SystemClipboard;
use infra::command_recent::CommandRecentDirectories;
use infra::config_loader::load_config;
use infra::editors::TerminalEditorLauncher;
use infra::fs_directories::FsDirectories;
use infra::git_forge::GitRepositoryBrowser;
use infra::git_head::GitHeadReader;
use infra::ipc::HookServer;
use infra::keyboard_layout::CommandKeyboardLayout;
use infra::notifier::DesktopNotifier;
use infra::opener::BrowserOpener;
use infra::paths::AppPaths;
use infra::project_store::TomlProjectStore;
use infra::providers::claude::{ClaudeProvider, ClaudeRecentProjects};
use infra::pty::PtyHost;
use infra::shell::shell_command;
use tui::keymap::{KeyLayouts, Keymap};
use tui::theme::Theme;
use tui::{Services, UiEvent};

use crate::commands::config::config_path;
use crate::logging;

pub fn run_tui(explicit_config: Option<PathBuf>) -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let _log_guard = logging::init(&paths.log_dir())?;
    let config_file = config_path(explicit_config)?;
    let config = load_config(&config_file)?;
    let layouts = KeyLayouts::from_config(&config.layout_keys())
        .map_err(|errors| invalid(&config_file, "layout keys", &errors))?;
    let keymap = Keymap::from_config(&config.keys)
        .map_err(|errors| invalid(&config_file, "key bindings", &errors))?
        .with_layouts(layouts);
    let theme = Theme::from_config(&config.theme)
        .map_err(|errors| invalid(&config_file, "theme", &errors))?;

    let (sender, events) = mpsc::channel();
    let host: Arc<dyn ProcessHost> = Arc::new(PtyHost::new(process_sink(sender.clone())));
    let hook_server = start_hook_server(&paths, sender.clone());
    let hook_bridge = hook_server.as_ref().and_then(|server| {
        let program = std::env::current_exe().ok()?;
        Some(HookBridge {
            program,
            socket: server.socket().to_path_buf(),
        })
    });

    let registry = providers(&config)?;
    let services = services(&config, &paths, registry, host, hook_bridge);
    tui::run(services, keymap, theme, events, sender).context("terminal UI failed")?;
    drop(hook_server);
    Ok(())
}

fn providers(config: &Config) -> anyhow::Result<ProviderRegistry> {
    let mut registry = ProviderRegistry::default();
    let claude = config.provider("claude");
    registry.register(Arc::new(ClaudeProvider::new(
        claude.command.unwrap_or_else(|| "claude".into()),
        claude.args,
        ClaudeProvider::default_projects_root(),
    )));
    registry.set_default(&ProviderId::new(&config.general.default_provider))?;
    Ok(registry)
}

fn services(
    config: &Config,
    paths: &AppPaths,
    registry: ProviderRegistry,
    host: Arc<dyn ProcessHost>,
    hook_bridge: Option<HookBridge>,
) -> Services {
    let opener: Arc<dyn UrlOpener> = Arc::new(BrowserOpener);
    Services {
        projects: ProjectService::new(
            Arc::new(TomlProjectStore::new(paths.projects_file())),
            Arc::new(FsDirectories::new()),
        )
        .with_recent(vec![
            Arc::new(ClaudeRecentProjects::new(
                ClaudeProvider::default_projects_root(),
            )),
            Arc::new(CommandRecentDirectories::zoxide()),
        ]),
        sessions: SessionService::new(
            registry.clone(),
            host.clone(),
            hook_bridge,
            config.sessions.remote_control_on_create,
        ),
        shells: ShellService::new(
            host.clone(),
            shell_command(config.terminal.shell.as_deref()),
        ),
        status: StatusTracker::new(registry),
        notifications: NotificationService::new(
            Arc::new(DesktopNotifier),
            config.notifications.clone(),
        ),
        editors: EditorService::new(
            Arc::new(TerminalEditorLauncher::from_env(config.launchers.clone())),
            config.editor_specs(),
            config.editor.default.clone(),
        )
        .with_git_ui(config.git_ui_spec()),
        layout: keyboard_layout(&config.keyboard_layout),
        browser: Arc::new(GitRepositoryBrowser::new(
            opener.clone(),
            config.forge.hosts.clone(),
        )),
        opener,
        clipboard: Arc::new(SystemClipboard::new()),
        branches: Arc::new(GitHeadReader),
        host,
    }
}

fn keyboard_layout(config: &KeyboardLayoutConfig) -> LayoutService {
    if !config.enabled {
        return LayoutService::disabled();
    }
    LayoutService::new(
        Some(Arc::new(CommandKeyboardLayout::new(
            config.current_command.clone(),
            config.select_command.clone(),
        ))),
        config.english.clone(),
    )
}

fn process_sink(sender: Sender<UiEvent>) -> infra::pty::ProcessSink {
    Arc::new(move |event| {
        let _ = sender.send(UiEvent::Process(event));
    })
}

fn start_hook_server(paths: &AppPaths, sender: Sender<UiEvent>) -> Option<HookServer> {
    let socket = paths.hook_socket(std::process::id());
    let sink: infra::ipc::HookSink = Arc::new(move |message| {
        let _ = sender.send(UiEvent::Hook(message));
    });
    match HookServer::start(socket, sink) {
        Ok(server) => Some(server),
        Err(error) => {
            tracing::warn!("status hooks disabled: {error}");
            None
        }
    }
}

fn invalid(file: &std::path::Path, what: &str, errors: &[String]) -> anyhow::Error {
    anyhow!(
        "invalid {what} in {}:\n  {}",
        file.display(),
        errors.join("\n  ")
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use domain::HookMessage;

    use super::*;

    #[test]
    fn claude_is_the_default_provider_and_unknown_defaults_are_rejected() {
        let registry = providers(&Config::default()).unwrap();
        assert_eq!(
            registry.default_provider().unwrap().id(),
            ProviderId::new("claude")
        );

        let mut config = Config::default();
        config.general.default_provider = "gpt".into();
        assert!(providers(&config).is_err());
    }

    #[test]
    fn hook_server_forwards_hooks_into_the_ui_events() {
        let state = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            config_dir: state.path().into(),
            data_dir: state.path().into(),
            state_dir: state.path().into(),
        };
        let (sender, events) = mpsc::channel();

        let server = start_hook_server(&paths, sender).unwrap();
        let message = HookMessage {
            provider: ProviderId::new("claude"),
            event: "Stop".into(),
            payload: "{}".into(),
            origin: None,
        };
        infra::ipc::send_hook(server.socket(), &message).unwrap();

        match events.recv_timeout(Duration::from_secs(5)).unwrap() {
            UiEvent::Hook(received) => assert_eq!(received, message),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn hook_server_failure_disables_hooks_instead_of_stopping_the_app() {
        let state = tempfile::tempdir().unwrap();
        let blocked = state.path().join("file");
        std::fs::write(&blocked, "").unwrap();
        let paths = AppPaths {
            config_dir: blocked.clone(),
            data_dir: blocked.clone(),
            state_dir: blocked,
        };

        assert!(start_hook_server(&paths, mpsc::channel().0).is_none());
    }
}
