use std::collections::HashSet;

use domain::{AgentStatus, Project, Session};

use crate::app::App;
use crate::state::fuzzy_match;

impl App {
    pub(crate) fn project_status(&self, project: &Project) -> AgentStatus {
        AgentStatus::aggregate(
            self.services
                .sessions
                .running()
                .filter(|s| s.project_path == project.path)
                .map(|s| self.services.status.status(&s.id)),
        )
    }

    pub(crate) fn project_needs_attention(&self, project: &Project) -> bool {
        self.services
            .sessions
            .running()
            .filter(|s| s.project_path == project.path)
            .any(|s| self.services.status.status(&s.id).wants_attention())
    }

    pub(crate) fn session_status(&self, session: &Session) -> AgentStatus {
        match self.services.sessions.origin(session) {
            Some(origin) => self.services.status.status(origin),
            None => AgentStatus::Idle,
        }
    }

    pub(crate) fn reload_projects(&mut self) {
        match self.services.projects.list() {
            Ok(projects) => self.projects.replace(projects, |a, b| a.id == b.id),
            Err(error) => self.error(error),
        }
        self.refilter_projects();
        self.refresh_branches();
        self.reload_sessions();
    }

    pub(crate) fn refresh_branches(&mut self) {
        self.branches = self
            .projects
            .all()
            .iter()
            .filter_map(|p| Some((p.id.clone(), self.services.branches.branch(&p.path)?)))
            .collect();
    }

    pub(crate) fn reload_sessions(&mut self) {
        let Some(project) = self.selected_project().cloned() else {
            self.sessions.replace(Vec::new(), |_, _| false);
            return;
        };
        match self.services.sessions.list(&project) {
            Ok(entries) => {
                if let Some(active) = self.active.as_mut()
                    && let Some(fresh) = entries.iter().find(|e| e.session.id == active.id)
                {
                    *active = fresh.session.clone();
                }
                self.sessions
                    .replace(entries, |a, b| a.session.id == b.session.id);
            }
            Err(error) => self.error(error),
        }
        self.refilter_sessions();
    }

    pub(crate) fn refresh_attention_filters(&mut self) {
        let before = self.selected_project().map(|p| p.id.clone());
        self.refilter_projects();
        if self.selected_project().map(|p| p.id.clone()) == before {
            self.refilter_sessions();
        } else {
            self.reload_sessions();
        }
    }

    pub(crate) fn refilter_projects(&mut self) {
        let query = self.projects.query.clone();
        let attention_only = self.projects.attention_only;
        let keep: HashSet<_> = self
            .projects
            .all()
            .iter()
            .filter(|p| {
                fuzzy_match(&p.name, &query) || fuzzy_match(&p.path.to_string_lossy(), &query)
            })
            .filter(|p| !attention_only || self.project_needs_attention(p))
            .map(|p| p.id.clone())
            .collect();
        self.projects.refilter(|p| keep.contains(&p.id));
    }

    pub(crate) fn refilter_sessions(&mut self) {
        let query = self.sessions.query.clone();
        let attention_only = self.sessions.attention_only;
        let keep: HashSet<_> = self
            .sessions
            .all()
            .iter()
            .filter(|e| fuzzy_match(&e.session.title, &query))
            .filter(|e| !attention_only || self.session_status(&e.session).wants_attention())
            .map(|e| e.session.id.clone())
            .collect();
        self.sessions.refilter(|e| keep.contains(&e.session.id));
    }
}
