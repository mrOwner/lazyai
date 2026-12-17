use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::action::{Action, CopyCommand};
use crate::app::{App, Focus};
use crate::copy_mode::{Effect, Motion, ObjectKind, Search, Token, find_hints, quote};
use crate::copy_view::{CopyView, HintPicker, SearchPrompt};
use crate::input::encode_paste;
use crate::keymap::{Context, KeyChord, Lookup};

impl App {
    pub(crate) fn enter_copy_mode(&mut self) {
        let (pane, process, area) = if self.focus == Focus::Terminal {
            (
                Focus::Terminal,
                self.terminal_process(),
                self.areas.terminal,
            )
        } else {
            (Focus::Session, self.active_process(), self.areas.session)
        };
        let Some(process) = process else {
            self.error("nothing running to copy from");
            return;
        };
        let Some(history) = self.services.host.history(process) else {
            return;
        };
        self.copy = Some(CopyView::new(pane, process, history, area.height as usize));
        self.focus = pane;
    }

    pub(crate) fn copying(&self) -> bool {
        self.copy
            .as_ref()
            .is_some_and(|view| view.pane == self.focus)
    }

    pub(crate) fn copy_in(&self, pane: Focus) -> Option<&CopyView> {
        self.copy.as_ref().filter(|view| view.pane == pane)
    }

    pub(crate) fn handle_copy_key(&mut self, key: KeyEvent) {
        let chord = KeyChord::from_event(&key);
        if self.pane_action(&key) {
            return;
        }
        let popup_action = match self.keymap.action(Context::Popup, &[chord]) {
            Lookup::Matched(action) => Some(action),
            _ => None,
        };
        let Some(view) = self.copy.as_mut() else {
            return;
        };
        if let Some(picker) = view.hints.as_mut() {
            let effect = pick_hint(picker, &key, popup_action);
            if !matches!(effect, PickResult::Waiting) {
                view.hints = None;
            }
            match effect {
                PickResult::Chosen(text, as_quote) => {
                    let effect = if as_quote {
                        Effect::Quote(text)
                    } else {
                        Effect::Yank(text)
                    };
                    self.apply_copy_effect(effect);
                }
                PickResult::Waiting | PickResult::Dismissed => {}
            }
            return;
        }
        if let Some(prompt) = view.search.as_mut() {
            match popup_action {
                Some(Action::Confirm) => {
                    let search = Search::new(prompt.input.text(), prompt.forward);
                    view.search = None;
                    if !view.machine.set_search(search) {
                        self.error("pattern not found");
                    }
                }
                Some(Action::Cancel) => view.search = None,
                _ => {
                    prompt.input.handle(&key);
                }
            }
            return;
        }

        if view.pending.is_empty()
            && view.counting
            && let Some(digit) = count_digit(&key, true)
        {
            let effect = view.machine.feed(Token::Count(digit));
            self.apply_copy_effect(effect);
            return;
        }
        view.pending.push(chord);
        let lookup = if view.machine.awaiting_object_kind() {
            self.keymap.copy(Context::CopyObject, &view.pending)
        } else if view.machine.awaiting_object() {
            match self.keymap.copy(Context::CopyObject, &view.pending) {
                Lookup::Matched(scope @ (CopyCommand::Inner | CopyCommand::Around)) => {
                    Lookup::Matched(scope)
                }
                _ => self.keymap.copy(Context::Copy, &view.pending),
            }
        } else {
            self.keymap.copy(Context::Copy, &view.pending)
        };
        let token = match lookup {
            Lookup::Pending => return,
            Lookup::Matched(command) => Some(token_for(command)),
            Lookup::NoMatch => count_digit(&key, view.counting).map(Token::Count),
        };
        view.pending.clear();
        let Some(token) = token else {
            view.counting = false;
            return;
        };
        view.counting = matches!(token, Token::Count(_));
        let effect = view.machine.feed(token);
        self.apply_copy_effect(effect);
    }

    fn pane_action(&mut self, key: &KeyEvent) -> bool {
        let Some(view) = self.copy.as_ref() else {
            return false;
        };
        if view.hints.is_some() || view.search.is_some() || !view.pending.is_empty() {
            return false;
        }
        let context = if view.pane == Focus::Terminal {
            Context::Terminal
        } else {
            Context::Session
        };
        match self.keymap.action(context, &[KeyChord::from_event(key)]) {
            Lookup::Matched(Action::CopyMode) => self.copy = None,
            Lookup::Matched(action) => self.dispatch(action),
            _ => return false,
        }
        true
    }

    fn apply_copy_effect(&mut self, effect: Effect) {
        match effect {
            Effect::None => {}
            Effect::Yank(text) => match self.services.clipboard.copy(&text) {
                Ok(()) => self.info(format!("copied {} characters", text.chars().count())),
                Err(error) => self.error(error),
            },
            Effect::Quote(text) => {
                if let Some(view) = self.copy.take() {
                    let modes = self.services.host.input_modes(view.process);
                    let bytes = encode_paste(&quote(&text), modes);
                    if let Err(error) = self.services.host.write(view.process, &bytes) {
                        self.error(error);
                    }
                }
            }
            Effect::StartSearch { forward } => {
                if let Some(view) = self.copy.as_mut() {
                    view.search = Some(SearchPrompt {
                        input: Default::default(),
                        forward,
                    });
                }
            }
            Effect::StartHints => {
                if let Some(view) = self.copy.as_mut() {
                    let viewport = view.machine.viewport();
                    let hints = find_hints(view.machine.grid(), viewport.top..viewport.bottom());
                    if hints.is_empty() {
                        self.info("nothing to hint");
                    } else {
                        view.hints = Some(HintPicker {
                            hints,
                            typed: String::new(),
                        });
                    }
                }
            }
            Effect::ExitToInsert => self.copy = None,
            Effect::FocusLeft => {
                self.copy = None;
                self.set_focus(self.left_focus);
            }
        }
    }
}

enum PickResult {
    Waiting,
    Dismissed,
    Chosen(String, bool),
}

fn pick_hint(picker: &mut HintPicker, key: &KeyEvent, action: Option<Action>) -> PickResult {
    if matches!(action, Some(Action::Cancel)) {
        return PickResult::Dismissed;
    }
    let KeyCode::Char(c) = key.code else {
        return PickResult::Dismissed;
    };
    let as_quote = c.is_uppercase();
    picker.typed.push(c.to_ascii_lowercase());
    let candidates: Vec<_> = picker
        .hints
        .iter()
        .filter(|h| h.label.starts_with(&picker.typed))
        .collect();
    match candidates.as_slice() {
        [] => PickResult::Dismissed,
        [hint] if hint.label == picker.typed => PickResult::Chosen(hint.text.clone(), as_quote),
        _ => PickResult::Waiting,
    }
}

fn count_digit(key: &KeyEvent, counting: bool) -> Option<u8> {
    if key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
    {
        return None;
    }
    match key.code {
        KeyCode::Char(c @ '1'..='9') => Some(c as u8 - b'0'),
        KeyCode::Char('0') if counting => Some(0),
        _ => None,
    }
}

fn token_for(command: CopyCommand) -> Token {
    use CopyCommand as C;
    match command {
        C::Left => Token::Motion(Motion::Left),
        C::Right => Token::Motion(Motion::Right),
        C::Up => Token::Motion(Motion::Up),
        C::Down => Token::Motion(Motion::Down),
        C::WordForward => Token::Motion(Motion::WordForward),
        C::WordBackward => Token::Motion(Motion::WordBackward),
        C::WordEnd => Token::Motion(Motion::WordEnd),
        C::BigWordForward => Token::Motion(Motion::BigWordForward),
        C::BigWordBackward => Token::Motion(Motion::BigWordBackward),
        C::LineStart => Token::Motion(Motion::LineStart),
        C::FirstNonBlank => Token::Motion(Motion::FirstNonBlank),
        C::LineEnd => Token::Motion(Motion::LineEnd),
        C::Top => Token::Motion(Motion::Top),
        C::Bottom => Token::Motion(Motion::Bottom),
        C::HalfPageUp => Token::Motion(Motion::HalfPageUp),
        C::HalfPageDown => Token::Motion(Motion::HalfPageDown),
        C::PageUp => Token::Motion(Motion::PageUp),
        C::PageDown => Token::Motion(Motion::PageDown),
        C::ScreenTop => Token::Motion(Motion::ScreenTop),
        C::ScreenMiddle => Token::Motion(Motion::ScreenMiddle),
        C::ScreenBottom => Token::Motion(Motion::ScreenBottom),
        C::Yank => Token::Yank,
        C::YankLine => Token::YankLine,
        C::Quote => Token::Quote,
        C::Visual => Token::VisualChar,
        C::VisualLine => Token::VisualLine,
        C::VisualBlock => Token::VisualBlock,
        C::SearchForward => Token::SearchForward,
        C::SearchBackward => Token::SearchBackward,
        C::NextMatch => Token::NextMatch,
        C::PrevMatch => Token::PrevMatch,
        C::Hints => Token::Hint,
        C::Cancel => Token::Cancel,
        C::Insert => Token::ExitToInsert,
        C::FocusLeft => Token::FocusLeft,
        C::Inner => Token::Inner,
        C::Around => Token::Around,
        C::Word => Token::Object(ObjectKind::Word),
        C::BigWord => Token::Object(ObjectKind::BigWord),
        C::AnyQuote => Token::Object(ObjectKind::AnyQuote),
        C::DoubleQuote => Token::Object(ObjectKind::DoubleQuote),
        C::SingleQuote => Token::Object(ObjectKind::SingleQuote),
        C::Backtick => Token::Object(ObjectKind::Backtick),
        C::Paren => Token::Object(ObjectKind::Paren),
        C::Bracket => Token::Object(ObjectKind::Bracket),
        C::Brace => Token::Object(ObjectKind::Brace),
        C::Angle => Token::Object(ObjectKind::Angle),
        C::Paragraph => Token::Object(ObjectKind::Paragraph),
        C::CodeBlock => Token::Object(ObjectKind::CodeBlock),
    }
}
