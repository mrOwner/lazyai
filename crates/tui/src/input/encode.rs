use domain::ports::InputModes;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Bytes a terminal would send to a program for this key press.
pub fn encode_key(key: &KeyEvent, modes: InputModes) -> Vec<u8> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let body: Vec<u8> = match key.code {
        KeyCode::Char(c) if ctrl => control_byte(c).map(|b| vec![b]).unwrap_or_default(),
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter if shift || alt => return b"\x1b\r".to_vec(),
        KeyCode::Enter => b"\r".to_vec(),
        KeyCode::Tab => b"\t".to_vec(),
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace => b"\x7f".to_vec(),
        KeyCode::Esc => b"\x1b".to_vec(),
        KeyCode::Up => cursor(b'A', modes, key.modifiers),
        KeyCode::Down => cursor(b'B', modes, key.modifiers),
        KeyCode::Right => cursor(b'C', modes, key.modifiers),
        KeyCode::Left => cursor(b'D', modes, key.modifiers),
        KeyCode::Home => cursor(b'H', modes, key.modifiers),
        KeyCode::End => cursor(b'F', modes, key.modifiers),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::Insert => b"\x1b[2~".to_vec(),
        KeyCode::F(n) => function_key(n),
        _ => Vec::new(),
    };
    let is_cursor_key = matches!(
        key.code,
        KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End
    );
    if alt && !body.is_empty() && !is_cursor_key {
        let mut prefixed = vec![0x1b];
        prefixed.extend(body);
        return prefixed;
    }
    body
}

/// Pasted text, wrapped in bracketed paste markers when the program asked for them.
pub fn encode_paste(text: &str, modes: InputModes) -> Vec<u8> {
    if modes.bracketed_paste {
        let mut bytes = b"\x1b[200~".to_vec();
        bytes.extend(text.replace("\x1b[201~", "").as_bytes());
        bytes.extend(b"\x1b[201~");
        bytes
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

fn control_byte(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        'A'..='Z' => Some(c as u8 - b'A' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '/' | '_' | '7' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    }
}

fn cursor(final_byte: u8, modes: InputModes, modifiers: KeyModifiers) -> Vec<u8> {
    let modifier = modifier_param(modifiers);
    if modifier > 1 {
        return format!("\x1b[1;{modifier}{}", final_byte as char).into_bytes();
    }
    let introducer = if modes.application_cursor { b'O' } else { b'[' };
    vec![0x1b, introducer, final_byte]
}

fn modifier_param(modifiers: KeyModifiers) -> u8 {
    let mut value = 1;
    if modifiers.contains(KeyModifiers::SHIFT) {
        value += 1;
    }
    if modifiers.contains(KeyModifiers::ALT) {
        value += 2;
    }
    if modifiers.contains(KeyModifiers::CONTROL) {
        value += 4;
    }
    value
}

fn function_key(n: u8) -> Vec<u8> {
    let text = match n {
        1 => "\x1bOP".to_string(),
        2 => "\x1bOQ".to_string(),
        3 => "\x1bOR".to_string(),
        4 => "\x1bOS".to_string(),
        5 => "\x1b[15~".to_string(),
        6..=10 => format!("\x1b[{}~", n + 11),
        11 | 12 => format!("\x1b[{}~", n + 12),
        _ => String::new(),
    };
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers) -> Vec<u8> {
        encode_key(&KeyEvent::new(code, modifiers), InputModes::default())
    }

    #[test]
    fn encodes_control_and_alt_characters() {
        assert_eq!(key(KeyCode::Char('c'), KeyModifiers::CONTROL), vec![3]);
        assert_eq!(
            key(KeyCode::Char('x'), KeyModifiers::ALT),
            b"\x1bx".to_vec()
        );
        assert_eq!(
            key(KeyCode::Char('ж'), KeyModifiers::NONE),
            "ж".as_bytes().to_vec()
        );
    }

    #[test]
    fn arrows_follow_application_cursor_mode() {
        let app = InputModes {
            application_cursor: true,
            bracketed_paste: false,
        };
        assert_eq!(key(KeyCode::Up, KeyModifiers::NONE), b"\x1b[A".to_vec());
        assert_eq!(
            encode_key(&KeyEvent::new(KeyCode::Up, KeyModifiers::NONE), app),
            b"\x1bOA".to_vec()
        );
        assert_eq!(
            key(KeyCode::Left, KeyModifiers::CONTROL),
            b"\x1b[1;5D".to_vec()
        );
    }

    #[test]
    fn shift_enter_sends_a_newline_without_submitting() {
        assert_eq!(key(KeyCode::Enter, KeyModifiers::SHIFT), b"\x1b\r".to_vec());
    }

    #[test]
    fn paste_is_bracketed_only_when_requested() {
        let bracketed = InputModes {
            application_cursor: false,
            bracketed_paste: true,
        };
        assert_eq!(
            encode_paste("a\nb", bracketed),
            b"\x1b[200~a\nb\x1b[201~".to_vec()
        );
        assert_eq!(
            encode_paste("a\nb", InputModes::default()),
            b"a\rb".to_vec()
        );
        assert_eq!(
            encode_paste("a\r\nb\r\n", InputModes::default()),
            b"a\rb\r".to_vec()
        );
    }

    #[test]
    fn every_named_key_has_its_terminal_sequence() {
        let none = KeyModifiers::NONE;
        let cases: &[(KeyCode, KeyModifiers, &[u8])] = &[
            (KeyCode::Enter, none, b"\r"),
            (KeyCode::Enter, KeyModifiers::ALT, b"\x1b\r"),
            (KeyCode::Tab, none, b"\t"),
            (KeyCode::BackTab, KeyModifiers::SHIFT, b"\x1b[Z"),
            (KeyCode::Backspace, none, b"\x7f"),
            (KeyCode::Backspace, KeyModifiers::ALT, b"\x1b\x7f"),
            (KeyCode::Esc, none, b"\x1b"),
            (KeyCode::Down, none, b"\x1b[B"),
            (KeyCode::Right, none, b"\x1b[C"),
            (KeyCode::Left, none, b"\x1b[D"),
            (KeyCode::Home, none, b"\x1b[H"),
            (KeyCode::End, none, b"\x1b[F"),
            (KeyCode::PageUp, none, b"\x1b[5~"),
            (KeyCode::PageDown, none, b"\x1b[6~"),
            (KeyCode::Delete, none, b"\x1b[3~"),
            (KeyCode::Insert, none, b"\x1b[2~"),
            (KeyCode::Up, KeyModifiers::SHIFT, b"\x1b[1;2A"),
            (KeyCode::Up, KeyModifiers::ALT, b"\x1b[1;3A"),
            (
                KeyCode::Right,
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                b"\x1b[1;6C",
            ),
            (KeyCode::F(1), none, b"\x1bOP"),
            (KeyCode::F(2), none, b"\x1bOQ"),
            (KeyCode::F(3), none, b"\x1bOR"),
            (KeyCode::F(4), none, b"\x1bOS"),
            (KeyCode::F(5), none, b"\x1b[15~"),
            (KeyCode::F(6), none, b"\x1b[17~"),
            (KeyCode::F(10), none, b"\x1b[21~"),
            (KeyCode::F(11), none, b"\x1b[23~"),
            (KeyCode::F(12), none, b"\x1b[24~"),
            (KeyCode::F(13), none, b""),
            (KeyCode::Char(' '), KeyModifiers::CONTROL, b"\x00"),
            (KeyCode::Char('['), KeyModifiers::CONTROL, b"\x1b"),
            (KeyCode::Char('\\'), KeyModifiers::CONTROL, b"\x1c"),
            (KeyCode::Char(']'), KeyModifiers::CONTROL, b"\x1d"),
            (KeyCode::Char('^'), KeyModifiers::CONTROL, b"\x1e"),
            (KeyCode::Char('/'), KeyModifiers::CONTROL, b"\x1f"),
            (KeyCode::Char('?'), KeyModifiers::CONTROL, b"\x7f"),
            (KeyCode::Char('A'), KeyModifiers::CONTROL, b"\x01"),
            (KeyCode::Char('z'), KeyModifiers::CONTROL, b"\x1a"),
            (KeyCode::Char('é'), KeyModifiers::CONTROL, b""),
            (
                KeyCode::Char('d'),
                KeyModifiers::CONTROL | KeyModifiers::ALT,
                b"\x1b\x04",
            ),
            (KeyCode::Null, none, b""),
        ];
        for (code, modifiers, expected) in cases {
            assert_eq!(
                key(*code, *modifiers),
                expected.to_vec(),
                "{code:?} {modifiers:?}"
            );
        }
    }
}
