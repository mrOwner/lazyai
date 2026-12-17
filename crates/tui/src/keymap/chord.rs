use std::fmt;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// One key press with modifiers, normalized so that config strings and
/// terminal events compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

impl KeyChord {
    pub fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        normalize(code, modifiers)
    }

    pub fn from_event(event: &KeyEvent) -> Self {
        Self::new(event.code, event.modifiers)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut modifiers = KeyModifiers::NONE;
        let mut rest = text;
        loop {
            let lower = rest.to_ascii_lowercase();
            let (prefix, flag) = if lower.starts_with("ctrl+") {
                ("ctrl+", KeyModifiers::CONTROL)
            } else if lower.starts_with("alt+") {
                ("alt+", KeyModifiers::ALT)
            } else if lower.starts_with("shift+") {
                ("shift+", KeyModifiers::SHIFT)
            } else {
                break;
            };
            if rest.len() == prefix.len() {
                break;
            }
            modifiers |= flag;
            rest = &rest[prefix.len()..];
        }
        let code = parse_code(rest).ok_or_else(|| format!("unknown key: {text:?}"))?;
        Ok(Self::new(code, modifiers))
    }
}

fn parse_code(text: &str) -> Option<KeyCode> {
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(KeyCode::Char(c));
    }
    let code = match text.to_ascii_lowercase().as_str() {
        "enter" | "return" | "cr" => KeyCode::Enter,
        "esc" | "escape" => KeyCode::Esc,
        "tab" => KeyCode::Tab,
        "backtab" => KeyCode::BackTab,
        "space" => KeyCode::Char(' '),
        "backspace" | "bs" => KeyCode::Backspace,
        "delete" | "del" => KeyCode::Delete,
        "insert" => KeyCode::Insert,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        other => {
            let number = other.strip_prefix('f')?.parse::<u8>().ok()?;
            (1..=24).contains(&number).then_some(KeyCode::F(number))?
        }
    };
    Some(code)
}

fn normalize(code: KeyCode, modifiers: KeyModifiers) -> KeyChord {
    let mut modifiers =
        modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT);
    let code = match code {
        KeyCode::Char(c) => {
            modifiers.remove(KeyModifiers::SHIFT);
            let ctrl = modifiers.contains(KeyModifiers::CONTROL);
            match c {
                '7' | '_' if ctrl => KeyCode::Char('/'),
                '@' | '2' if ctrl => KeyCode::Char(' '),
                c if ctrl => KeyCode::Char(c.to_ascii_lowercase()),
                c => KeyCode::Char(c),
            }
        }
        KeyCode::BackTab => {
            modifiers.remove(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        KeyCode::Tab if modifiers.contains(KeyModifiers::SHIFT) => {
            modifiers.remove(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        other => other,
    };
    KeyChord { code, modifiers }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            f.write_str("ctrl+")?;
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            f.write_str("alt+")?;
        }
        if self.modifiers.contains(KeyModifiers::SHIFT) {
            f.write_str("shift+")?;
        }
        match self.code {
            KeyCode::Char(' ') => f.write_str("space"),
            KeyCode::Char(c) => write!(f, "{c}"),
            KeyCode::F(n) => write!(f, "f{n}"),
            other => f.write_str(code_name(other)),
        }
    }
}

fn code_name(code: KeyCode) -> &'static str {
    match code {
        KeyCode::Enter => "enter",
        KeyCode::Esc => "esc",
        KeyCode::Tab => "tab",
        KeyCode::BackTab => "backtab",
        KeyCode::Backspace => "backspace",
        KeyCode::Delete => "delete",
        KeyCode::Insert => "insert",
        KeyCode::Up => "up",
        KeyCode::Down => "down",
        KeyCode::Left => "left",
        KeyCode::Right => "right",
        KeyCode::Home => "home",
        KeyCode::End => "end",
        KeyCode::PageUp => "pageup",
        KeyCode::PageDown => "pagedown",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(code: KeyCode, modifiers: KeyModifiers) -> KeyChord {
        KeyChord::from_event(&KeyEvent::new(code, modifiers))
    }

    #[test]
    fn parses_modifiers_and_named_keys() {
        assert_eq!(
            KeyChord::parse("ctrl+space").unwrap(),
            event(KeyCode::Char(' '), KeyModifiers::CONTROL)
        );
        assert_eq!(
            KeyChord::parse("Enter").unwrap(),
            event(KeyCode::Enter, KeyModifiers::NONE)
        );
        assert_eq!(
            KeyChord::parse("alt+f12").unwrap(),
            event(KeyCode::F(12), KeyModifiers::ALT)
        );
        assert_eq!(
            KeyChord::parse("ctrl++").unwrap(),
            event(KeyCode::Char('+'), KeyModifiers::CONTROL)
        );
        assert!(KeyChord::parse("hyper+x").is_err());
    }

    #[test]
    fn uppercase_letters_match_shifted_terminal_events() {
        assert_eq!(
            KeyChord::parse("O").unwrap(),
            event(KeyCode::Char('O'), KeyModifiers::SHIFT)
        );
    }

    #[test]
    fn ctrl_slash_matches_every_encoding_terminals_send() {
        let slash = KeyChord::parse("ctrl+/").unwrap();
        assert_eq!(slash, event(KeyCode::Char('7'), KeyModifiers::CONTROL));
        assert_eq!(slash, event(KeyCode::Char('_'), KeyModifiers::CONTROL));
        assert_eq!(slash, event(KeyCode::Char('/'), KeyModifiers::CONTROL));
    }

    #[test]
    fn ctrl_letters_ignore_case() {
        assert_eq!(
            KeyChord::parse("ctrl+H").unwrap(),
            event(KeyCode::Char('h'), KeyModifiers::CONTROL)
        );
    }

    #[test]
    fn display_is_valid_config_syntax() {
        for text in [
            "ctrl+space",
            "enter",
            "esc",
            "tab",
            "backtab",
            "backspace",
            "delete",
            "insert",
            "up",
            "down",
            "left",
            "right",
            "home",
            "end",
            "pageup",
            "pagedown",
            "f5",
            "alt+x",
            "ctrl+/",
            "G",
            "shift+up",
        ] {
            let chord = KeyChord::parse(text).unwrap();
            assert_eq!(
                KeyChord::parse(&chord.to_string()).unwrap(),
                chord,
                "{text}"
            );
            assert_eq!(chord.to_string(), text);
        }
    }
}
