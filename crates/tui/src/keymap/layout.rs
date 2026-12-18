use ratatui::crossterm::event::KeyCode;

use super::KeyChord;

const RUSSIAN_TO_LATIN: &[(char, char)] = &[
    ('й', 'q'),
    ('ц', 'w'),
    ('у', 'e'),
    ('к', 'r'),
    ('е', 't'),
    ('н', 'y'),
    ('г', 'u'),
    ('ш', 'i'),
    ('щ', 'o'),
    ('з', 'p'),
    ('х', '['),
    ('ъ', ']'),
    ('ф', 'a'),
    ('ы', 's'),
    ('в', 'd'),
    ('а', 'f'),
    ('п', 'g'),
    ('р', 'h'),
    ('о', 'j'),
    ('л', 'k'),
    ('д', 'l'),
    ('ж', ';'),
    ('э', '\''),
    ('я', 'z'),
    ('ч', 'x'),
    ('с', 'c'),
    ('м', 'v'),
    ('и', 'b'),
    ('т', 'n'),
    ('ь', 'm'),
    ('б', ','),
    ('ю', '.'),
    ('ё', '`'),
    ('Х', '{'),
    ('Ъ', '}'),
    ('Ж', ':'),
    ('Э', '"'),
    ('Б', '<'),
    ('Ю', '>'),
    ('Ё', '~'),
];

/// The keyboard layout a key was typed in. Keys typed in the Russian ЙЦУКЕН
/// layout stand for the Latin keys at the same places.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyLayout {
    #[default]
    Latin,
    Russian,
}

impl KeyLayout {
    pub fn of(chord: &KeyChord) -> Self {
        match chord.code {
            KeyCode::Char(c) if latin_of(c).is_some() => KeyLayout::Russian,
            _ => KeyLayout::Latin,
        }
    }

    /// Russian when the text has a letter of the Russian layout.
    pub fn of_text(text: &str) -> Self {
        if text.chars().any(|c| latin_of(c).is_some()) {
            KeyLayout::Russian
        } else {
            KeyLayout::Latin
        }
    }

    /// The Latin key that types `c` in any known layout.
    pub fn key_of(c: char) -> char {
        latin_of(c).unwrap_or(c)
    }

    /// The same physical key in the Latin layout.
    pub fn to_latin(chord: KeyChord) -> KeyChord {
        match chord.code {
            KeyCode::Char(c) => match latin_of(c) {
                Some(latin) => KeyChord::new(KeyCode::Char(latin), chord.modifiers),
                None => chord,
            },
            _ => chord,
        }
    }

    /// The letter this layout types with the key of the Latin `letter`.
    pub fn localize(self, letter: char) -> char {
        match self {
            KeyLayout::Latin => letter,
            KeyLayout::Russian => RUSSIAN_TO_LATIN
                .iter()
                .find(|&&(_, latin)| latin == letter)
                .map_or(letter, |&(russian, _)| russian),
        }
    }
}

fn latin_of(c: char) -> Option<char> {
    if let Some(&(_, latin)) = RUSSIAN_TO_LATIN.iter().find(|&&(russian, _)| russian == c) {
        return Some(latin);
    }
    let lower = c.to_lowercase().next()?;
    let &(_, latin) = RUSSIAN_TO_LATIN
        .iter()
        .find(|&&(russian, latin)| russian == lower && latin.is_ascii_alphabetic())?;
    Some(latin.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(text: &str) -> KeyChord {
        KeyChord::parse(text).unwrap()
    }

    #[test]
    fn russian_keys_stand_for_the_latin_keys_at_the_same_place() {
        assert_eq!(KeyLayout::to_latin(chord("ы")), chord("s"));
        assert_eq!(KeyLayout::to_latin(chord("Ы")), chord("S"));
        assert_eq!(KeyLayout::to_latin(chord("Ю")), chord(">"));
        assert_eq!(KeyLayout::to_latin(chord("ctrl+в")), chord("ctrl+d"));
        assert_eq!(KeyLayout::to_latin(chord("s")), chord("s"));
        assert_eq!(KeyLayout::to_latin(chord("esc")), chord("esc"));
    }

    #[test]
    fn layout_of_a_key_and_its_letters() {
        assert_eq!(KeyLayout::of(&chord("ы")), KeyLayout::Russian);
        assert_eq!(KeyLayout::of(&chord("Ж")), KeyLayout::Russian);
        assert_eq!(KeyLayout::of(&chord("s")), KeyLayout::Latin);
        assert_eq!(KeyLayout::of(&chord("enter")), KeyLayout::Latin);
        assert_eq!(KeyLayout::Russian.localize('a'), 'ф');
        assert_eq!(KeyLayout::Russian.localize('m'), 'ь');
        assert_eq!(KeyLayout::Latin.localize('a'), 'a');
        assert_eq!(KeyLayout::of_text("go пр"), KeyLayout::Russian);
        assert_eq!(KeyLayout::of_text("go 42"), KeyLayout::Latin);
        assert_eq!(KeyLayout::key_of('ы'), 's');
        assert_eq!(KeyLayout::key_of('s'), 's');
    }
}
