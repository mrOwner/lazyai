use domain::Session;

use crate::app::{App, Focus};
use crate::popup::{Confirmed, Popup};

impl App {
    pub(crate) fn confirm_delete_session(&mut self) {
        let Some(entry) = self.sessions.selected().cloned() else {
            return;
        };
        self.popup = Some(Popup::Confirm {
            title: "Delete session".into(),
            message: format!(
                "Delete \"{}\"?\nThe transcript is removed from disk.",
                entry.session.title
            ),
            on_yes: Confirmed::DeleteSession(entry.session),
        });
    }

    pub(crate) fn close_session(&mut self) {
        let Some(entry) = self.sessions.selected().cloned() else {
            return;
        };
        let session = entry.session;
        let origin = self.services.sessions.origin(&session).cloned();
        let was_active = self.active_process().is_some()
            && self.active_process() == self.services.sessions.process(&session);
        match self.services.sessions.close(&session) {
            Ok(true) => {
                if let Some(origin) = origin {
                    self.services.status.forget(&origin);
                }
                if was_active {
                    self.active = None;
                    self.normal = None;
                }
                self.reload_sessions();
                self.info(format!("closed \"{}\"; enter resumes it", session.title));
            }
            Ok(false) => self.info(format!("\"{}\" is not running", session.title)),
            Err(error) => self.error(error),
        }
    }

    pub(crate) fn toggle_remote_control(&mut self) {
        let Some(session) = self.remote_control_target() else {
            self.error("no running session to switch remote control for");
            return;
        };
        let status = self.session_status(&session);
        match self
            .services
            .sessions
            .toggle_remote_control(&session, status)
        {
            Ok(()) => self.info(format!("remote control toggled for \"{}\"", session.title)),
            Err(error) => self.error(error),
        }
    }

    fn remote_control_target(&self) -> Option<Session> {
        match self.focus {
            Focus::Sessions => self.sessions.selected().map(|e| e.session.clone()),
            Focus::Projects => {
                let project = self.selected_project()?;
                let in_project = |s: &&Session| s.project_path == project.path;
                self.active
                    .as_ref()
                    .filter(|s| in_project(s) && self.services.sessions.process(s).is_some())
                    .or_else(|| self.services.sessions.running().find(in_project))
                    .cloned()
            }
            Focus::Session | Focus::Terminal => self.active.clone(),
        }
    }

    pub(crate) fn open_session(&mut self, session: &Session) {
        match self.services.sessions.open(session, self.session_size()) {
            Ok(_) => {
                self.active = Some(session.clone());
                self.normal = None;
                self.reload_sessions();
                self.set_focus(Focus::Session);
            }
            Err(error) => self.error(error),
        }
    }

    pub(crate) fn new_session(&mut self) {
        let Some(project) = self.selected_project().cloned() else {
            self.error("add a project first");
            return;
        };
        match self.services.sessions.create(&project, self.session_size()) {
            Ok((session, _)) => {
                self.active = Some(session.clone());
                self.normal = None;
                self.reload_sessions();
                self.sessions.select_where(|e| e.session.id == session.id);
                self.set_focus(Focus::Session);
            }
            Err(error) => self.error(error),
        }
    }
}
