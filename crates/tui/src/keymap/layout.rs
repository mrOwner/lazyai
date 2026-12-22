use std::collections::BTreeMap;
use std::sync::Arc;

use app::config::LayoutKeysConfig;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::KeyChord;

/// The keyboard layout a key was typed in; the default is Latin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyLayout(Option<Arc<[(char, char)]>>);

impl KeyLayout {
    /// The letter this layout types with the key of the Latin `letter`.
    pub fn localize(&self, letter: char) -> char {
        self.0
            .iter()
            .flat_map(|pairs| pairs.iter())
            .find(|&&(_, latin)| latin == letter)
            .map_or(letter, |&(typed, _)| typed)
    }

    fn latin_of(&self, c: char) -> Option<char> {
        self.0
            .iter()
            .flat_map(|pairs| pairs.iter())
            .find(|&&(typed, _)| typed == c)
            .map(|&(_, latin)| latin)
    }
}

/// Layouts whose keys act as the Latin keys at the same places, so commands
/// work whatever layout is selected.
#[derive(Debug, Clone, Default)]
pub struct KeyLayouts(Vec<KeyLayout>);

impl KeyLayouts {
    pub fn from_config(layouts: &BTreeMap<String, LayoutKeysConfig>) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut parsed = Vec::new();
        for (name, layout) in layouts {
            let typed: Vec<char> = layout.typed.chars().collect();
            let latin: Vec<char> = layout.latin.chars().collect();
            if typed.len() != latin.len() {
                errors.push(format!(
                    "layout_keys.{name}: typed has {} characters but latin has {}",
                    typed.len(),
                    latin.len()
                ));
            } else if !typed.is_empty() {
                let pairs: Arc<[(char, char)]> = typed.into_iter().zip(latin).collect();
                parsed.push(KeyLayout(Some(pairs)));
            }
        }
        if errors.is_empty() {
            Ok(Self(parsed))
        } else {
            Err(errors)
        }
    }

    pub fn of(&self, chord: &KeyChord) -> KeyLayout {
        match chord.code {
            KeyCode::Char(c) => self.layout_typing(c),
            _ => KeyLayout::default(),
        }
    }

    /// The first layout other than Latin that types a character of `text`.
    pub fn of_text(&self, text: &str) -> KeyLayout {
        text.chars()
            .map(|c| self.layout_typing(c))
            .find(|layout| layout.0.is_some())
            .unwrap_or_default()
    }

    /// The Latin key that types `c` in any known layout. An ASCII character
    /// is its own key: the Latin layout types it too.
    pub fn key_of(&self, c: char) -> char {
        if c.is_ascii() {
            return c;
        }
        self.latin_key(c).unwrap_or(c)
    }

    /// The same physical key in the Latin layout. With ctrl or alt held an
    /// ASCII character is translated too, as the Latin layout never types it
    /// with them at another place that matters.
    pub fn to_latin(&self, chord: KeyChord) -> KeyChord {
        let KeyCode::Char(c) = chord.code else {
            return chord;
        };
        let latin = if chord
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.latin_key(c).unwrap_or(c)
        } else {
            self.key_of(c)
        };
        KeyChord::new(KeyCode::Char(latin), chord.modifiers)
    }

    fn latin_key(&self, c: char) -> Option<char> {
        self.0.iter().find_map(|layout| layout.latin_of(c))
    }

    fn layout_typing(&self, c: char) -> KeyLayout {
        self.0
            .iter()
            .find(|layout| layout.latin_of(c).is_some())
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use app::config::Config;

    use super::*;

    fn chord(text: &str) -> KeyChord {
        KeyChord::parse(text).unwrap()
    }

    fn built_in() -> KeyLayouts {
        KeyLayouts::from_config(&Config::default().layout_keys()).unwrap()
    }

    #[test]
    fn russian_keys_stand_for_the_latin_keys_at_the_same_place() {
        let layouts = built_in();
        assert_eq!(layouts.to_latin(chord("ы")), chord("s"));
        assert_eq!(layouts.to_latin(chord("Ы")), chord("S"));
        assert_eq!(layouts.to_latin(chord("Ю")), chord(">"));
        assert_eq!(layouts.to_latin(chord("ctrl+в")), chord("ctrl+d"));
        assert_eq!(layouts.to_latin(chord("s")), chord("s"));
        assert_eq!(layouts.to_latin(chord("esc")), chord("esc"));
        assert_eq!(layouts.to_latin(chord("ctrl+.")), chord("ctrl+/"));
        assert_eq!(layouts.to_latin(chord(".")), chord("."));
        assert_eq!(layouts.key_of('.'), '.');
    }

    #[test]
    fn layout_of_a_key_and_its_letters() {
        let layouts = built_in();
        let russian = layouts.of(&chord("ы"));
        assert_eq!(layouts.of(&chord("Ж")), russian);
        assert_eq!(layouts.of(&chord("s")), KeyLayout::default());
        assert_eq!(layouts.of(&chord("enter")), KeyLayout::default());
        assert_eq!(russian.localize('a'), 'ф');
        assert_eq!(russian.localize('m'), 'ь');
        assert_eq!(KeyLayout::default().localize('a'), 'a');
        assert_eq!(layouts.of_text("go пр"), russian);
        assert_eq!(layouts.of_text("go 42"), KeyLayout::default());
        assert_eq!(layouts.key_of('ы'), 's');
        assert_eq!(layouts.key_of('s'), 's');
    }

    #[test]
    fn configured_layouts_are_checked_and_empty_ones_switched_off() {
        let layout = |typed: &str, latin: &str| LayoutKeysConfig {
            typed: typed.into(),
            latin: latin.into(),
        };
        let mixed = BTreeMap::from([
            ("russian".to_string(), layout("", "")),
            ("greek".to_string(), layout("ςερ", "wer")),
        ]);
        let layouts = KeyLayouts::from_config(&mixed).unwrap();
        assert_eq!(layouts.to_latin(chord("ε")), chord("e"));
        assert_eq!(layouts.to_latin(chord("ы")), chord("ы"));

        let broken = BTreeMap::from([("greek".to_string(), layout("ςε", "wer"))]);
        assert_eq!(
            KeyLayouts::from_config(&broken).unwrap_err(),
            ["layout_keys.greek: typed has 2 characters but latin has 3"]
        );
    }
}
