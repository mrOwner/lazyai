use domain::ProcessEvent;

use crate::app::{App, Focus};

impl App {
    pub(crate) fn handle_process_event(&mut self, event: ProcessEvent) {
        let ProcessEvent::Exited(process) = event else {
            return;
        };
        let _ = self.services.host.kill(process);
        if self.embedded == Some(process) {
            self.embedded = None;
            return;
        }
        if self.services.shells.forget(process) {
            if self.terminal_open && self.terminal_process().is_none() {
                self.terminal_open = false;
                if self.focus == Focus::Terminal {
                    self.focus = Focus::Session;
                }
            }
            return;
        }
        let was_active = self.active_process() == Some(process);
        if let Some(session) = self.services.sessions.forget(process) {
            self.services.status.forget(&session.id);
            if was_active {
                self.normal = None;
                if self.focus == Focus::Session {
                    self.focus = Focus::Sessions;
                }
            }
            self.reload_sessions();
        }
    }
}
