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
            Popup::AddProject(popup) => self.add_project_key(key, action, popup),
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
                        self.normal = None;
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
