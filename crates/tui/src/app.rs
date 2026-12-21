use std::io;
use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use app::services::SessionEntry;
use domain::{ProcessId, Project, ProjectId, Session, TermSize};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyEvent, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::supports_keyboard_enhancement;
use ratatui::layout::Rect;

use crate::event::UiEvent;
use crate::input::TextInput;
use crate::keymap::Keymap;
use crate::normal_view::NormalView;
use crate::popup::Popup;
use crate::services::Services;
use crate::state::FilteredList;
use crate::theme::Theme;
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Projects,
    Sessions,
    Session,
    Terminal,
}

#[derive(Debug, Clone)]
pub struct Flash {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

#[derive(Debug, Clone)]
pub struct ListSearch {
    pub target: Focus,
    pub input: TextInput,
}

/// Inner areas of the panes that host processes, from the last frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Areas {
    pub session: Rect,
    pub terminal: Rect,
    pub full: Rect,
}

pub struct App {
    pub(crate) services: Services,
    pub(crate) keymap: Keymap,
    pub(crate) theme: Theme,
    pub(crate) focus: Focus,
    pub(crate) left_focus: Focus,
    pub(crate) return_focus: Focus,
    pub(crate) projects: FilteredList<Project>,
    pub(crate) sessions: FilteredList<SessionEntry>,
    pub(crate) active: Option<Session>,
    pub(crate) normal: Option<NormalView>,
    pub(crate) terminal_open: bool,
    pub(crate) embedded: Option<ProcessId>,
    pub(crate) popup: Option<Popup>,
    pub(crate) search: Option<ListSearch>,
    pub(crate) pending: Vec<KeyEvent>,
    pub(crate) flash: Option<Flash>,
    pub(crate) app_focused: bool,
    pub(crate) tick: usize,
    pub(crate) areas: Areas,
    pub(crate) sizes: std::collections::HashMap<ProcessId, TermSize>,
    pub(crate) branches: std::collections::HashMap<ProjectId, String>,
    pub(crate) quit: bool,
}

const TICK: Duration = Duration::from_millis(120);

/// Runs the UI until the user quits. `events` must receive every process and
/// hook event; terminal input and ticks are produced here through `sender`.
pub fn run(
    services: Services,
    keymap: Keymap,
    theme: Theme,
    events: Receiver<UiEvent>,
    sender: Sender<UiEvent>,
) -> io::Result<()> {
    let mut terminal = ratatui::init();
    let enhanced = supports_keyboard_enhancement().unwrap_or(false);
    execute!(
        io::stdout(),
        EnableBracketedPaste,
        EnableFocusChange,
        EnableMouseCapture
    )?;
    if enhanced {
        execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        )?;
    }
    spawn_input(sender.clone());
    spawn_ticks(sender);

    let mut app = App::new(services, keymap, theme);
    let size = terminal.size()?;
    app.areas = ui::layout::areas(Rect::new(0, 0, size.width, size.height), &app);
    app.reload_projects();

    let result = (|| -> io::Result<()> {
        while !app.quit {
            terminal.draw(|frame| ui::draw(frame, &mut app))?;
            let Ok(event) = events.recv() else { break };
            app.handle(event);
            while let Ok(event) = events.try_recv() {
                app.handle(event);
            }
        }
        Ok(())
    })();

    if enhanced {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        io::stdout(),
        DisableBracketedPaste,
        DisableFocusChange,
        DisableMouseCapture
    );
    ratatui::restore();
    app.shutdown();
    result
}

fn spawn_input(sender: Sender<UiEvent>) {
    thread::spawn(move || {
        while let Ok(event) = event::read() {
            if sender.send(UiEvent::Terminal(event)).is_err() {
                break;
            }
        }
    });
}

fn spawn_ticks(sender: Sender<UiEvent>) {
    thread::spawn(move || {
        while sender.send(UiEvent::Tick).is_ok() {
            thread::sleep(TICK);
        }
    });
}

impl App {
    pub fn new(services: Services, keymap: Keymap, theme: Theme) -> Self {
        Self {
            services,
            keymap,
            theme,
            focus: Focus::Projects,
            left_focus: Focus::Projects,
            return_focus: Focus::Projects,
            projects: FilteredList::default(),
            sessions: FilteredList::default(),
            active: None,
            normal: None,
            terminal_open: false,
            embedded: None,
            popup: None,
            search: None,
            pending: Vec::new(),
            flash: None,
            app_focused: true,
            tick: 0,
            areas: Areas::default(),
            sizes: std::collections::HashMap::new(),
            branches: std::collections::HashMap::new(),
            quit: false,
        }
    }

    pub(crate) fn info(&mut self, text: impl Into<String>) {
        self.flash = Some(Flash {
            text: text.into(),
            error: false,
            at: Instant::now(),
        });
    }

    pub(crate) fn error(&mut self, error: impl std::fmt::Display) {
        tracing::warn!("{error}");
        self.flash = Some(Flash {
            text: error.to_string(),
            error: true,
            at: Instant::now(),
        });
    }

    pub(crate) fn selected_project(&self) -> Option<&Project> {
        self.projects.selected()
    }

    pub(crate) fn session_size(&self) -> TermSize {
        size_of(self.areas.session)
    }

    pub(crate) fn terminal_size(&self) -> TermSize {
        size_of(self.areas.terminal)
    }

    pub(crate) fn full_size(&self) -> TermSize {
        size_of(self.areas.full)
    }

    /// The session in the right pane: while the sessions list has focus, the
    /// selected session if it is running (a preview); otherwise the opened one.
    pub(crate) fn shown_session(&self) -> Option<&Session> {
        self.previewed_session().or(self.active.as_ref())
    }

    pub(crate) fn shown_process(&self) -> Option<ProcessId> {
        self.shown_session()
            .and_then(|s| self.services.sessions.process(s))
    }

    pub(crate) fn previewed_session(&self) -> Option<&Session> {
        if !matches!(self.focus, Focus::Projects | Focus::Sessions) {
            return None;
        }
        let session = &self.sessions.selected()?.session;
        self.services.sessions.process(session).map(|_| session)
    }

    pub(crate) fn active_process(&self) -> Option<ProcessId> {
        self.active
            .as_ref()
            .and_then(|s| self.services.sessions.process(s))
    }

    pub(crate) fn terminal_process(&self) -> Option<ProcessId> {
        self.selected_project()
            .and_then(|p| self.services.shells.get(&p.id))
    }

    pub(crate) fn fit(&mut self, process: ProcessId, area: Rect) {
        let size = size_of(area);
        if self.sizes.get(&process) == Some(&size) {
            return;
        }
        if self.services.host.resize(process, size).is_ok() {
            self.sizes.insert(process, size);
        }
    }

    fn shutdown(&mut self) {
        let running: Vec<ProcessId> = self
            .services
            .sessions
            .running()
            .filter_map(|s| self.services.sessions.process(s))
            .collect();
        for process in running {
            let _ = self.services.host.kill(process);
        }
    }
}

fn size_of(area: Rect) -> TermSize {
    TermSize {
        rows: area.height.max(2),
        cols: area.width.max(10),
    }
}

#[cfg(test)]
#[path = "app_tests/mod.rs"]
mod tests;
