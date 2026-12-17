use crate::action::Action;
use crate::app::{App, Focus, ListSearch};
use crate::input::TextInput;
use crate::keymap::Context;
use crate::popup::Popup;

impl App {
    pub(crate) fn dispatch(&mut self, action: Action) {
        match action {
            Action::Quit => self.request_quit(),
            Action::Help => {
                self.popup = Some(Popup::Help {
                    context: self.current_context(),
                    scroll: 0,
                })
            }
            Action::FocusNext => self.cycle_focus(1),
            Action::FocusPrev => self.cycle_focus(-1),
            Action::FocusLeft => self.focus_left(),
            Action::FocusRight => self.focus_session(),
            Action::FocusProjects => self.set_focus(Focus::Projects),
            Action::FocusSessions => self.set_focus(Focus::Sessions),
            Action::FocusSession => self.focus_session(),
            Action::MoveUp => self.move_in(self.focus, -1),
            Action::MoveDown => self.move_in(self.focus, 1),
            Action::MoveTop => self.move_to(self.focus, false),
            Action::MoveBottom => self.move_to(self.focus, true),
            Action::Select => self.select(),
            Action::Search => self.start_search(),
            Action::AttentionFilter => self.toggle_attention_filter(),
            Action::AddProject => self.open_add_project(),
            Action::DeleteProject => self.confirm_delete_project(),
            Action::RemoteControl => self.toggle_remote_control(),
            Action::OpenEditor => self.choose_editor(),
            Action::OpenRepository => self.open_repository(false),
            Action::OpenMergeRequest => self.open_repository(true),
            Action::NewSession => self.new_session(),
            Action::DeleteSession => self.confirm_delete_session(),
            Action::CopyMode => self.enter_copy_mode(),
            Action::ToggleTerminal => self.toggle_terminal(),
            Action::Confirm
            | Action::Cancel
            | Action::Next
            | Action::Prev
            | Action::Complete
            | Action::Yes
            | Action::No => {}
        }
    }

    pub(crate) fn current_context(&self) -> Context {
        match self.focus {
            Focus::Projects => Context::Projects,
            Focus::Sessions => Context::Sessions,
            Focus::Session if self.copy.is_some() => Context::Copy,
            Focus::Session => Context::Session,
            Focus::Terminal => Context::Terminal,
        }
    }

    pub(crate) fn set_focus(&mut self, focus: Focus) {
        if matches!(focus, Focus::Projects | Focus::Sessions) {
            self.left_focus = focus;
            self.copy = None;
        }
        if focus == Focus::Terminal && !self.terminal_open {
            return;
        }
        self.focus = focus;
        if focus == Focus::Session
            && let Some(id) = self.session_on_screen().cloned()
        {
            self.services.status.acknowledge(&id);
        }
    }

    fn cycle_focus(&mut self, step: isize) {
        let mut order = vec![Focus::Projects, Focus::Sessions, Focus::Session];
        if self.terminal_open {
            order.push(Focus::Terminal);
        }
        let current = order.iter().position(|f| *f == self.focus).unwrap_or(0) as isize;
        let next = (current + step).rem_euclid(order.len() as isize) as usize;
        match order[next] {
            Focus::Session => self.focus_session(),
            other => self.set_focus(other),
        }
    }

    fn focus_left(&mut self) {
        if matches!(self.focus, Focus::Session | Focus::Terminal) {
            self.set_focus(self.left_focus);
        }
    }

    fn focus_session(&mut self) {
        if self.active.is_none()
            && let Some(entry) = self.sessions.selected().cloned()
        {
            self.open_session(&entry.session);
            return;
        }
        self.set_focus(Focus::Session);
    }

    pub(crate) fn move_in(&mut self, target: Focus, delta: isize) {
        match target {
            Focus::Projects => {
                self.projects.move_by(delta);
                self.reload_sessions();
            }
            Focus::Sessions => self.sessions.move_by(delta),
            Focus::Session | Focus::Terminal => {}
        }
    }

    fn move_to(&mut self, target: Focus, end: bool) {
        match target {
            Focus::Projects => {
                if end {
                    self.projects.move_to_end()
                } else {
                    self.projects.move_to_start()
                }
                self.reload_sessions();
            }
            Focus::Sessions if end => self.sessions.move_to_end(),
            Focus::Sessions => self.sessions.move_to_start(),
            Focus::Session | Focus::Terminal => {}
        }
    }

    fn select(&mut self) {
        match self.focus {
            Focus::Projects => self.set_focus(Focus::Sessions),
            Focus::Sessions => {
                if let Some(entry) = self.sessions.selected().cloned() {
                    self.open_session(&entry.session);
                }
            }
            Focus::Session | Focus::Terminal => {}
        }
    }

    fn start_search(&mut self) {
        let target = match self.focus {
            Focus::Projects | Focus::Sessions => self.focus,
            Focus::Session | Focus::Terminal => return,
        };
        let query = match target {
            Focus::Projects => self.projects.query.clone(),
            _ => self.sessions.query.clone(),
        };
        self.search = Some(ListSearch {
            target,
            input: TextInput::with_text(query),
        });
    }

    fn toggle_attention_filter(&mut self) {
        match self.focus {
            Focus::Sessions => {
                self.sessions.attention_only = !self.sessions.attention_only;
                self.refilter_sessions();
            }
            _ => {
                self.projects.attention_only = !self.projects.attention_only;
                self.refilter_projects();
                self.reload_sessions();
            }
        }
    }

    fn request_quit(&mut self) {
        let running = self.services.sessions.running().count();
        if running == 0 {
            self.quit = true;
            return;
        }
        self.popup = Some(Popup::Confirm {
            title: "Quit".into(),
            message: format!("{running} running session(s) will be stopped. Quit?"),
            on_yes: crate::popup::Confirmed::Quit,
        });
    }
}
