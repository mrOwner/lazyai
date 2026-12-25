use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use crate::action::Action;
use crate::app::{App, Focus};

const WHEEL_LINES: isize = 3;

impl App {
    pub(crate) fn handle_mouse(&mut self, event: MouseEvent) {
        let up = match event.kind {
            MouseEventKind::ScrollUp => true,
            MouseEventKind::ScrollDown => false,
            _ => return,
        };
        if let Some(process) = self.embedded {
            let arrow = if up { KeyCode::Up } else { KeyCode::Down };
            self.forward(process, &[KeyEvent::new(arrow, KeyModifiers::NONE)]);
            return;
        }
        if self.popup.is_some() || self.search.is_some() {
            return;
        }
        let at = Position::new(event.column, event.row);
        if self.areas.session.contains(at) {
            self.wheel_in(Focus::Session, up);
        } else if self.terminal_open && self.areas.terminal.contains(at) {
            self.wheel_in(Focus::Terminal, up);
        } else if matches!(self.focus, Focus::Projects | Focus::Sessions) {
            self.dispatch(if up { Action::MoveUp } else { Action::MoveDown });
        }
    }

    fn wheel_in(&mut self, pane: Focus, up: bool) {
        if self.normal_in(pane).is_none() {
            if !up || self.process_in(pane).is_none() {
                return;
            }
            if pane == Focus::Session {
                self.focus_session();
            } else {
                self.set_focus(pane);
            }
            self.enter_normal_mode();
            if let Some(view) = self.normal.as_mut() {
                view.leaves_at_bottom = true;
            }
        }
        let Some(view) = self.normal.as_mut() else {
            return;
        };
        view.machine
            .scroll(if up { -WHEEL_LINES } else { WHEEL_LINES });
        if view.leaves_at_bottom && view.machine.at_bottom() && view.machine.selection().is_none() {
            self.normal = None;
        }
    }

    fn process_in(&self, pane: Focus) -> Option<domain::ProcessId> {
        match pane {
            Focus::Terminal => self.terminal_process(),
            _ => self.shown_process(),
        }
    }
}
