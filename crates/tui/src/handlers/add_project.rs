use std::path::PathBuf;

use ratatui::crossterm::event::KeyEvent;

use crate::action::Action;
use crate::app::App;
use crate::input::TextInput;
use crate::popup::{AddProject, Popup};

impl App {
    pub(crate) fn open_add_project(&mut self) {
        let mut popup = AddProject {
            input: TextInput::default(),
            recent: self.services.projects.recent(),
            candidates: app::services::Candidates {
                paths: Vec::new(),
                from_recent: true,
            },
            selected: None,
        };
        self.refresh_candidates(&mut popup);
        self.popup = Some(Popup::AddProject(popup));
    }

    pub(crate) fn refresh_candidates(&self, popup: &mut AddProject) {
        popup.candidates = self
            .services
            .projects
            .candidates(&popup.recent, popup.input.text());
        popup.selected =
            (popup.candidates.from_recent && !popup.candidates.paths.is_empty()).then_some(0);
    }

    pub(super) fn add_project_key(
        &mut self,
        key: KeyEvent,
        action: Option<Action>,
        mut popup: AddProject,
    ) -> Option<Popup> {
        let paths = &popup.candidates.paths;
        let chosen = popup.selected.and_then(|i| paths.get(i)).cloned();
        match action {
            Some(Action::Cancel) => return None,
            Some(Action::Confirm) => match chosen {
                Some(path) if popup.candidates.from_recent => {
                    return self.add_project(&path, popup);
                }
                Some(path) => {
                    popup.input.set(path);
                    self.refresh_candidates(&mut popup);
                }
                None => {
                    let path = popup.input.text().to_string();
                    return self.add_project(&path, popup);
                }
            },
            Some(Action::Next) if !paths.is_empty() => {
                popup.selected = Some(popup.selected.map_or(0, |i| (i + 1) % paths.len()));
            }
            Some(Action::Prev) if !paths.is_empty() => {
                popup.selected = Some(
                    popup
                        .selected
                        .map_or(paths.len() - 1, |i| (i + paths.len() - 1) % paths.len()),
                );
            }
            Some(Action::Complete) => {
                let choice = chosen
                    .or_else(|| (paths.len() == 1).then(|| paths[0].clone()))
                    .or_else(|| common_prefix(paths));
                if let Some(choice) = choice {
                    popup.input.set(choice);
                }
                self.refresh_candidates(&mut popup);
            }
            _ => {
                if popup.input.handle(&key) {
                    self.refresh_candidates(&mut popup);
                }
            }
        }
        Some(Popup::AddProject(popup))
    }

    fn add_project(&mut self, path: &str, popup: AddProject) -> Option<Popup> {
        match self.services.projects.add(&PathBuf::from(path)) {
            Ok(project) => {
                self.reload_projects();
                self.projects.select_where(|p| p.id == project.id);
                self.reload_sessions();
                self.info(format!("added {}", project.name));
                None
            }
            Err(error) => {
                self.error(error);
                Some(Popup::AddProject(popup))
            }
        }
    }
}

fn common_prefix(candidates: &[String]) -> Option<String> {
    let first = candidates.first()?;
    let mut prefix = first.clone();
    for candidate in &candidates[1..] {
        let common = prefix
            .chars()
            .zip(candidate.chars())
            .take_while(|(a, b)| a == b)
            .count();
        prefix = prefix.chars().take(common).collect();
    }
    Some(prefix)
}

#[cfg(test)]
mod tests {
    use super::common_prefix;

    #[test]
    fn common_prefix_of_completions() {
        let items = vec!["~/code/a/".to_string(), "~/code/ab/".to_string()];
        assert_eq!(common_prefix(&items).as_deref(), Some("~/code/a"));
        assert_eq!(common_prefix(&[]), None);
    }
}
