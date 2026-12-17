use domain::ProcessId;
use ratatui::crossterm::event::KeyEvent;

use crate::action::Action;
use crate::app::{App, Focus};
use crate::input::encode_key;
use crate::keymap::{Context, KeyChord, Lookup};

impl App {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        if let Some(process) = self.embedded {
            self.forward(process, &[key]);
            return;
        }
        if self.popup.is_some() {
            self.handle_popup_key(key);
            return;
        }
        if self.search.is_some() {
            self.handle_search_key(key);
            return;
        }
        match self.focus {
            Focus::Session if self.copy.is_some() => self.handle_copy_key(key),
            Focus::Terminal => {
                let process = self.terminal_process();
                self.handle_passthrough(key, Context::Terminal, process);
            }
            Focus::Session => match self.active_process() {
                Some(process) => self.handle_passthrough(key, Context::Session, Some(process)),
                None => self.handle_command_key(key, Context::Session),
            },
            Focus::Projects => self.handle_command_key(key, Context::Projects),
            Focus::Sessions => self.handle_command_key(key, Context::Sessions),
        }
    }

    pub(crate) fn pending_chords(&self) -> Vec<KeyChord> {
        self.pending.iter().map(KeyChord::from_event).collect()
    }

    fn handle_passthrough(&mut self, key: KeyEvent, context: Context, process: Option<ProcessId>) {
        self.pending.push(key);
        match self.keymap.action(context, &self.pending_chords()) {
            Lookup::Matched(action) => {
                self.pending.clear();
                self.dispatch(action);
            }
            Lookup::Pending => {}
            Lookup::NoMatch => {
                let keys = std::mem::take(&mut self.pending);
                if let Some(process) = process {
                    self.forward(process, &keys);
                }
            }
        }
    }

    fn handle_command_key(&mut self, key: KeyEvent, context: Context) {
        self.pending.push(key);
        let pressed = self.pending_chords();
        let local = self.keymap.action(context, &pressed);
        let global = self.keymap.action(Context::Global, &pressed);
        match (local, global) {
            (Lookup::Matched(action), _) | (Lookup::NoMatch, Lookup::Matched(action)) => {
                self.pending.clear();
                self.dispatch(action);
            }
            (Lookup::Pending, _) | (_, Lookup::Pending) => {}
            (Lookup::NoMatch, Lookup::NoMatch) => self.pending.clear(),
        }
    }

    pub(crate) fn forward(&mut self, process: ProcessId, keys: &[KeyEvent]) {
        let modes = self.services.host.input_modes(process);
        let bytes: Vec<u8> = keys.iter().flat_map(|k| encode_key(k, modes)).collect();
        if bytes.is_empty() {
            return;
        }
        if let Err(error) = self.services.host.write(process, &bytes) {
            self.error(error);
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        let chord = [KeyChord::from_event(&key)];
        let Some(search) = self.search.as_mut() else {
            return;
        };
        match self.keymap.action(Context::Popup, &chord) {
            Lookup::Matched(Action::Confirm) => {
                self.search = None;
                return;
            }
            Lookup::Matched(Action::Cancel) => {
                search.input.set("");
                let target = search.target;
                self.search = None;
                self.apply_query(target, String::new());
                return;
            }
            Lookup::Matched(Action::Next) => {
                let target = search.target;
                self.move_in(target, 1);
                return;
            }
            Lookup::Matched(Action::Prev) => {
                let target = search.target;
                self.move_in(target, -1);
                return;
            }
            _ => {}
        }
        if search.input.handle(&key) {
            let (target, query) = (search.target, search.input.text().to_string());
            self.apply_query(target, query);
        }
    }

    fn apply_query(&mut self, target: Focus, query: String) {
        match target {
            Focus::Projects => {
                self.projects.query = query;
                self.refilter_projects();
                self.reload_sessions();
            }
            _ => {
                self.sessions.query = query;
                self.refilter_sessions();
            }
        }
    }
}
