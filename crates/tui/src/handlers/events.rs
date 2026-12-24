use app::services::Visibility;
use domain::HookMessage;
use ratatui::crossterm::event::{Event, KeyEventKind};

use crate::app::{App, Focus};
use crate::event::UiEvent;

const BRANCH_REFRESH_TICKS: usize = 16;

impl App {
    pub(crate) fn handle(&mut self, event: UiEvent) {
        match event {
            UiEvent::Terminal(Event::Key(key)) if key.kind != KeyEventKind::Release => {
                self.handle_key(key);
            }
            UiEvent::Terminal(Event::Mouse(mouse)) => self.handle_mouse(mouse),
            UiEvent::Terminal(Event::Paste(text)) => self.handle_paste(&text),
            UiEvent::Terminal(Event::FocusGained) => {
                self.app_focused = true;
                self.refresh_branches();
                if let Some(id) = self.session_on_screen().cloned() {
                    self.services.status.acknowledge(&id);
                    self.refresh_attention_filters();
                }
            }
            UiEvent::Terminal(Event::FocusLost) => self.app_focused = false,
            UiEvent::Terminal(_) => {}
            UiEvent::Process(event) => self.handle_process_event(event),
            UiEvent::Hook(message) => self.handle_hook(&message),
            UiEvent::Tick => {
                self.tick = self.tick.wrapping_add(1);
                if self.tick.is_multiple_of(BRANCH_REFRESH_TICKS) {
                    self.refresh_branches();
                }
            }
        }
        self.sync_keyboard_layout();
    }

    fn sync_keyboard_layout(&mut self) {
        let to_the_ai = self.focus == Focus::Session
            && !self.in_normal_mode()
            && self.active_process().is_some();
        let typing = self.embedded.is_none()
            && self.popup.is_none()
            && self.search.is_none()
            && (to_the_ai || self.normal_prompt_open());
        if let Err(error) = self.services.layout.set_typing(typing) {
            self.error(error);
        }
    }

    fn handle_hook(&mut self, message: &HookMessage) {
        if let Some(origin) = &message.origin
            && self
                .services
                .sessions
                .running_session(&domain::SessionId::new(origin))
                .is_none()
        {
            return;
        }
        self.follow_transcript_switch(message);
        let Some(change) = self.services.status.apply(message) else {
            return;
        };
        let visible = self.session_on_screen().cloned();
        let session = self
            .services
            .sessions
            .running_session(&change.session_id)
            .cloned();
        let project_name = session
            .as_ref()
            .and_then(|s| {
                self.projects
                    .all()
                    .iter()
                    .find(|p| p.path == s.project_path)
            })
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let title = session
            .as_ref()
            .map(|s| s.title.clone())
            .unwrap_or_default();
        let visibility = Visibility {
            app_focused: self.app_focused,
            visible_session: visible.as_ref(),
        };
        if let Err(error) =
            self.services
                .notifications
                .on_change(&change, visibility, &project_name, &title)
        {
            tracing::warn!("notification failed: {error}");
        }
        if visible.as_ref() == Some(&change.session_id) && self.app_focused {
            self.services.status.acknowledge(&change.session_id);
        }
        self.refresh_attention_filters();
        self.reload_sessions();
    }

    fn follow_transcript_switch(&mut self, message: &HookMessage) {
        let (Some(origin), Some(reported)) = (
            message.origin.as_deref().map(domain::SessionId::new),
            self.services.status.reported_session(message),
        ) else {
            return;
        };
        if origin == reported {
            return;
        }
        if let Some(active) = self.active.as_mut()
            && self.services.sessions.origin(active) == Some(&origin)
        {
            active.id = reported.clone();
        }
        self.services.sessions.follow(&origin, reported);
    }

    pub(crate) fn session_on_screen(&self) -> Option<&domain::SessionId> {
        if self.embedded.is_some() {
            return None;
        }
        let shown = self.shown_session()?;
        Some(self.services.sessions.origin(shown).unwrap_or(&shown.id))
    }

    fn handle_paste(&mut self, text: &str) {
        if let Some(popup) = self.popup.take() {
            self.popup = Some(match popup {
                crate::popup::Popup::AddProject(mut add) => {
                    let joined = format!("{}{}", add.input.text(), text.trim());
                    add.input.set(joined);
                    self.refresh_candidates(&mut add);
                    crate::popup::Popup::AddProject(add)
                }
                other => other,
            });
            return;
        }
        if let Some(search) = self.search.as_mut() {
            let joined = format!("{}{}", search.input.text(), text);
            search.input.set(joined);
            return;
        }
        let target = match self.focus {
            _ if self.embedded.is_some() => self.embedded,
            _ if self.in_normal_mode() => None,
            Focus::Terminal => self.terminal_process(),
            Focus::Session => self.active_process(),
            _ => None,
        };
        if let Some(process) = target {
            let modes = self.services.host.input_modes(process);
            let bytes = crate::input::encode_paste(text, modes);
            if let Err(error) = self.services.host.write(process, &bytes) {
                self.error(error);
            }
        }
    }
}
