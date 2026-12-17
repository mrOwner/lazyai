use std::path::PathBuf;

use ratatui::crossterm::event::KeyEvent;

use crate::action::Action;
use crate::app::App;
use crate::keymap::{Context, KeyChord, Lookup};
use crate::popup::{Confirmed, Popup};

impl App {
    pub(crate) fn handle_popup_key(&mut self, key: KeyEvent) {
        let Some(popup) = self.popup.take() else {
            return;
        };
        let action = match self
            .keymap
            .action(Context::Popup, &[KeyChord::from_event(&key)])
        {
            Lookup::Matched(action) => Some(action),
            _ => None,
        };
        self.popup = match popup {
            Popup::AddProject {
                input,
                completions,
                selected,
            } => self.add_project_key(key, action, input, completions, selected),
            Popup::Confirm {
                title,
                message,
                on_yes,
            } => match action {
                Some(Action::Yes | Action::Confirm) => {
                    self.confirmed(on_yes);
                    None
                }
                Some(Action::No | Action::Cancel) => None,
                _ => Some(Popup::Confirm {
                    title,
                    message,
                    on_yes,
                }),
            },
            Popup::ChooseEditor { names, selected } => match action {
                Some(Action::Confirm) => {
                    if let Some(name) = names.get(selected) {
                        let name = name.clone();
                        self.open_editor(&name);
                    }
                    None
                }
                Some(Action::Cancel) => None,
                Some(Action::Next) => Some(Popup::ChooseEditor {
                    selected: (selected + 1) % names.len().max(1),
                    names,
                }),
                Some(Action::Prev) => Some(Popup::ChooseEditor {
                    selected: (selected + names.len().saturating_sub(1)) % names.len().max(1),
                    names,
                }),
                _ => Some(Popup::ChooseEditor { names, selected }),
            },
            Popup::Help { context, scroll } => match action {
                Some(Action::Cancel | Action::Confirm) => None,
                Some(Action::Next) => Some(Popup::Help {
                    context,
                    scroll: scroll.saturating_add(1),
                }),
                Some(Action::Prev) => Some(Popup::Help {
                    context,
                    scroll: scroll.saturating_sub(1),
                }),
                _ => match self
                    .keymap
                    .action(Context::Global, &[KeyChord::from_event(&key)])
                {
                    Lookup::Matched(Action::Help | Action::Quit) => None,
                    _ => Some(Popup::Help { context, scroll }),
                },
            },
        };
    }

    fn add_project_key(
        &mut self,
        key: KeyEvent,
        action: Option<Action>,
        mut input: crate::input::TextInput,
        mut completions: Vec<String>,
        mut selected: Option<usize>,
    ) -> Option<Popup> {
        match action {
            Some(Action::Cancel) => return None,
            Some(Action::Confirm) => {
                if let Some(choice) = selected.and_then(|i| completions.get(i)) {
                    input.set(choice.clone());
                    selected = None;
                    completions = self.services.projects.complete_path(input.text());
                } else {
                    let path = PathBuf::from(input.text());
                    return match self.services.projects.add(&path) {
                        Ok(project) => {
                            self.reload_projects();
                            self.projects.select_where(|p| p.id == project.id);
                            self.reload_sessions();
                            self.info(format!("added {}", project.name));
                            None
                        }
                        Err(error) => {
                            self.error(error);
                            Some(Popup::AddProject {
                                input,
                                completions,
                                selected,
                            })
                        }
                    };
                }
            }
            Some(Action::Next) if !completions.is_empty() => {
                selected = Some(selected.map_or(0, |i| (i + 1) % completions.len()));
            }
            Some(Action::Prev) if !completions.is_empty() => {
                selected = Some(selected.map_or(completions.len() - 1, |i| {
                    (i + completions.len() - 1) % completions.len()
                }));
            }
            Some(Action::Complete) => {
                let choice = selected
                    .and_then(|i| completions.get(i))
                    .or_else(|| (completions.len() == 1).then(|| &completions[0]))
                    .cloned()
                    .or_else(|| common_prefix(&completions));
                if let Some(choice) = choice {
                    input.set(choice);
                }
                selected = None;
                completions = self.services.projects.complete_path(input.text());
            }
            _ => {
                if input.handle(&key) {
                    selected = None;
                    completions = self.services.projects.complete_path(input.text());
                }
            }
        }
        Some(Popup::AddProject {
            input,
            completions,
            selected,
        })
    }

    fn confirmed(&mut self, confirmed: Confirmed) {
        let result = match confirmed {
            Confirmed::DeleteProject(id) => self.services.projects.remove(&id).map(|()| {
                self.reload_projects();
            }),
            Confirmed::Quit => {
                self.quit = true;
                Ok(())
            }
            Confirmed::DeleteSession(session) => {
                let origin = self
                    .services
                    .sessions
                    .origin(&session)
                    .cloned()
                    .unwrap_or_else(|| session.id.clone());
                self.services.sessions.delete(&session).map(|()| {
                    self.services.status.forget(&origin);
                    if self.active.as_ref().is_some_and(|a| a.id == session.id) {
                        self.active = None;
                        self.copy = None;
                    }
                    self.reload_sessions();
                })
            }
        };
        if let Err(error) = result {
            self.error(error);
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
