use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::action::Action;
use crate::app::App;
use crate::keymap::{KeyChord, KeyLayout};
use crate::normal_mode::{Pos, jump_targets};
use crate::normal_view::{JumpPicker, NormalView};

impl App {
    pub(super) fn start_jump(&mut self) {
        if let Some(view) = self.normal.as_mut() {
            view.jump = Some(JumpPicker {
                input: Default::default(),
                targets: Vec::new(),
            });
        }
    }

    pub(super) fn jumping(&self) -> bool {
        self.normal.as_ref().is_some_and(|view| view.jump.is_some())
    }

    pub(super) fn handle_jump_key(&mut self, key: &KeyEvent, action: Option<Action>) {
        let Some(view) = self.normal.as_mut() else {
            return;
        };
        let Some(picker) = view.jump.as_mut() else {
            return;
        };
        let target = match action {
            Some(Action::Cancel) => None,
            Some(Action::Confirm) => picker.targets.first().map(|t| t.pos),
            _ => match labelled(picker, key) {
                Some(pos) => Some(pos),
                None => {
                    if picker.input.handle(key) {
                        refresh_targets(view);
                    }
                    return;
                }
            },
        };
        view.jump = None;
        if let Some(pos) = target {
            view.machine.jump_to(pos);
        }
    }
}

fn labelled(picker: &JumpPicker, key: &KeyEvent) -> Option<Pos> {
    let chord = KeyLayout::to_latin(KeyChord::from_event(key));
    let KeyCode::Char(c) = chord.code else {
        return None;
    };
    if !chord.modifiers.is_empty() {
        return None;
    }
    picker
        .targets
        .iter()
        .find(|target| target.label == Some(c))
        .map(|target| target.pos)
}

fn refresh_targets(view: &mut NormalView) {
    let viewport = view.machine.viewport();
    if let Some(picker) = view.jump.as_mut() {
        picker.targets = jump_targets(
            view.machine.grid(),
            viewport.top..viewport.bottom(),
            view.machine.cursor(),
            picker.input.text(),
            KeyLayout::key_of,
        );
    }
}
