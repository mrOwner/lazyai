use std::path::Path;
use std::sync::Arc;

use app::ProviderRegistry;
use app::config::{Config, NotificationsConfig, ThemeConfig};
use app::services::{
    EditorService, LayoutService, NotificationService, ProjectService, SessionService,
    ShellService, StatusTracker,
};
use domain::ports::{EditorPlacement, EditorSpec};
use domain::testing::{
    FakeEditorLauncher, FakeHost, FakeProvider, FixedBranches, FixedRecent, IdentityDirectories,
    MemoryProjects, RecordingBrowser, RecordingClipboard, RecordingLayout, RecordingNotifier,
    RecordingOpener,
};
use domain::{CommandSpec, HookMessage, ProcessEvent, ProcessId, ProviderId};
use ratatui::crossterm::event::{Event, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::app::{App, Areas, Focus};
use crate::event::UiEvent;
use crate::keymap::{KeyChord, Keymap};
use crate::services::Services;
use crate::theme::Theme;

pub const ALPHA: &str = "/w/alpha";
pub const BETA: &str = "/w/beta";

pub struct Harness {
    pub app: App,
    pub host: Arc<FakeHost>,
    pub provider: Arc<FakeProvider>,
    pub notifier: Arc<RecordingNotifier>,
    pub clipboard: Arc<RecordingClipboard>,
    pub browser: Arc<RecordingBrowser>,
    pub opener: Arc<RecordingOpener>,
    pub editors: Arc<FakeEditorLauncher>,
    pub layout: Arc<RecordingLayout>,
    pub branches: Arc<FixedBranches>,
}

pub fn harness() -> Harness {
    harness_with_editors(Config::default().editor_specs())
}

pub fn harness_with_editors(editors: Vec<EditorSpec>) -> Harness {
    let host = Arc::new(FakeHost::default());
    let provider = Arc::new(
        FakeProvider::new("claude")
            .with_session("s-old", Path::new(ALPHA), "old talk", 100)
            .with_session("s-new", Path::new(ALPHA), "new talk", 10),
    );
    let notifier = Arc::new(RecordingNotifier::default());
    let clipboard = Arc::new(RecordingClipboard::default());
    let browser = Arc::new(RecordingBrowser::default());
    let opener = Arc::new(RecordingOpener::default());
    let editor_launcher = Arc::new(FakeEditorLauncher::default());
    let layout = Arc::new(RecordingLayout::starting_on("ru"));
    let branches = Arc::new(FixedBranches::default());
    branches.set(ALPHA, "main");
    let mut registry = ProviderRegistry::default();
    registry.register(provider.clone());
    let services = Services {
        projects: ProjectService::new(
            Arc::new(MemoryProjects::with(&[ALPHA, BETA])),
            Arc::new(IdentityDirectories),
        )
        .with_recent(vec![Arc::new(FixedRecent::of(&[
            "/w/gamma",
            ALPHA,
            "/code/Delta-API",
        ]))]),
        sessions: SessionService::new(registry.clone(), host.clone(), None, false),
        shells: ShellService::new(host.clone(), CommandSpec::new("/bin/sh")),
        status: StatusTracker::new(registry),
        notifications: NotificationService::new(notifier.clone(), NotificationsConfig::default()),
        editors: EditorService::new(editor_launcher.clone(), editors, "nvim".into())
            .with_git_ui(Config::default().git_ui_spec()),
        layout: LayoutService::new(Some(layout.clone()), "en".into()),
        browser: browser.clone(),
        opener: opener.clone(),
        clipboard: clipboard.clone(),
        branches: branches.clone(),
        host: host.clone(),
    };
    let theme = Theme::from_config(&ThemeConfig::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut app = App::new(services, Keymap::defaults(), theme);
    app.areas = Areas {
        session: Rect::new(31, 1, 100, 30),
        terminal: Rect::new(1, 33, 130, 8),
        full: Rect::new(0, 0, 132, 42),
    };
    app.reload_projects();
    Harness {
        app,
        host,
        provider,
        notifier,
        clipboard,
        browser,
        opener,
        editors: editor_launcher,
        layout,
        branches,
    }
}

pub fn embedded_editor() -> Vec<EditorSpec> {
    vec![EditorSpec {
        name: "helix".into(),
        command: vec!["hx".into(), "{path}".into()],
        terminal: true,
        placement: EditorPlacement::Embedded,
    }]
}

impl Harness {
    /// Presses keys written as in the config: `"g g"`, `"ctrl+space"`, `"esc"`.
    pub fn press(&mut self, keys: &str) {
        for text in keys.split(' ') {
            let chord = KeyChord::parse(text).unwrap_or_else(|e| panic!("{e}"));
            self.app.handle(UiEvent::Terminal(Event::Key(KeyEvent::new(
                chord.code,
                chord.modifiers,
            ))));
        }
    }

    pub fn press_raw(&mut self, key: KeyEvent) {
        self.app.handle(UiEvent::Terminal(Event::Key(key)));
    }

    pub fn wheel(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        self.app.handle(UiEvent::Terminal(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })));
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.press_raw(KeyEvent::new(
                ratatui::crossterm::event::KeyCode::Char(c),
                KeyModifiers::NONE,
            ));
        }
    }

    pub fn paste(&mut self, text: &str) {
        self.app
            .handle(UiEvent::Terminal(Event::Paste(text.into())));
    }

    pub fn event(&mut self, event: Event) {
        self.app.handle(UiEvent::Terminal(event));
    }

    pub fn exited(&mut self, process: ProcessId) {
        self.host.exit(process);
        self.app
            .handle(UiEvent::Process(ProcessEvent::Exited(process)));
    }

    pub fn hook(&mut self, event: &str, session: &str) {
        self.hook_reporting(event, session, session);
    }

    /// A hook from the process launched as `origin` whose provider reports `reported`.
    pub fn hook_reporting(&mut self, event: &str, origin: &str, reported: &str) {
        self.app.handle(UiEvent::Hook(HookMessage {
            provider: ProviderId::new("claude"),
            event: event.into(),
            payload: reported.into(),
            origin: Some(origin.into()),
        }));
    }

    pub fn project_names(&self) -> Vec<String> {
        self.app
            .projects
            .visible()
            .map(|p| p.name.clone())
            .collect()
    }

    pub fn session_titles(&self) -> Vec<String> {
        self.app
            .sessions
            .visible()
            .map(|e| e.session.title.clone())
            .collect()
    }

    pub fn selected_project(&self) -> String {
        self.app
            .selected_project()
            .map(|p| p.name.clone())
            .unwrap_or_default()
    }

    pub fn focus(&self) -> Focus {
        self.app.focus
    }

    pub fn active_process(&self) -> ProcessId {
        self.app
            .active_process()
            .unwrap_or_else(|| panic!("no active session process"))
    }

    pub fn flash(&self) -> String {
        self.app
            .flash
            .as_ref()
            .map(|f| f.text.clone())
            .unwrap_or_default()
    }

    /// Opens the newest stored session of alpha and returns its process.
    pub fn open_new_talk(&mut self) -> ProcessId {
        self.press("2 enter");
        self.active_process()
    }
}
