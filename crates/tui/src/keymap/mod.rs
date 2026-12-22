mod bindings;
mod chord;
mod context;
mod defaults;
mod layout;

use std::collections::BTreeMap;

use app::config::{Config, KeyBinding};
use ratatui::crossterm::event::KeyModifiers;

pub use bindings::{Bindings, Lookup, parse_sequence};
pub use chord::KeyChord;
pub use context::Context;
pub use layout::{KeyLayout, KeyLayouts};

use crate::action::{Action, NormalCommand};
use crate::named::Named;

/// All key bindings: built-in defaults overridden by the user's `[keys.*]` tables.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    actions: BTreeMap<&'static str, Bindings<Action>>,
    normal: BTreeMap<&'static str, Bindings<NormalCommand>>,
    layouts: KeyLayouts,
}

impl Keymap {
    pub fn defaults() -> Self {
        let mut keymap = Keymap::default();
        match KeyLayouts::from_config(&Config::default().layout_keys()) {
            Ok(layouts) => keymap.layouts = layouts,
            Err(errors) => unreachable!("built-in layout keys are invalid: {errors:?}"),
        }
        for (context, name, keys) in defaults::DEFAULTS {
            let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
            if let Err(error) = keymap.set(*context, name, &keys) {
                unreachable!("built-in key binding is invalid: {error}");
            }
        }
        keymap
    }

    /// Defaults with the user's overrides applied. An override replaces every
    /// default key of that action in that context; an empty list unbinds it.
    pub fn from_config(
        user: &BTreeMap<String, BTreeMap<String, KeyBinding>>,
    ) -> Result<Self, Vec<String>> {
        let mut keymap = Self::defaults();
        let mut errors = Vec::new();
        for (context_name, table) in user {
            let Some(context) = Context::from_name(context_name) else {
                errors.push(format!("keys.{context_name}: unknown context"));
                continue;
            };
            for (name, binding) in table {
                let keys: Vec<String> = binding
                    .alternatives()
                    .into_iter()
                    .map(String::from)
                    .collect();
                if let Err(error) = keymap.set(context, name, &keys) {
                    errors.push(format!("keys.{context_name}.{name}: {error}"));
                }
            }
        }
        if errors.is_empty() {
            Ok(keymap)
        } else {
            Err(errors)
        }
    }

    /// The same bindings with keys of other layouts read as `layouts` says.
    pub fn with_layouts(mut self, layouts: KeyLayouts) -> Self {
        self.layouts = layouts;
        self
    }

    pub fn layouts(&self) -> &KeyLayouts {
        &self.layouts
    }

    /// Keys held with ctrl or alt that match nothing as typed are looked up
    /// again as the Latin keys at the same places.
    pub fn action(&self, context: Context, pressed: &[KeyChord]) -> Lookup<Action> {
        let Some(bindings) = self.actions.get(context.name()) else {
            return Lookup::NoMatch;
        };
        match bindings.lookup(pressed) {
            Lookup::NoMatch if pressed.iter().all(held_with_ctrl_or_alt) => {
                let latin: Vec<KeyChord> = pressed
                    .iter()
                    .map(|&chord| self.layouts.to_latin(chord))
                    .collect();
                bindings.lookup(&latin)
            }
            found => found,
        }
    }

    pub fn normal(&self, context: Context, pressed: &[KeyChord]) -> Lookup<NormalCommand> {
        self.normal
            .get(context.name())
            .map(|b| b.lookup(pressed))
            .unwrap_or(Lookup::NoMatch)
    }

    pub fn action_keys(&self, context: Context, action: Action) -> Vec<String> {
        self.actions
            .get(context.name())
            .map(|b| b.keys_for(&action))
            .unwrap_or_default()
    }

    pub fn describe(&self, context: Context) -> Vec<(String, &'static str)> {
        let mut lines: Vec<(String, &'static str)> = match context {
            Context::Normal | Context::NormalObject => self
                .normal
                .get(context.name())
                .map(|b| b.entries().map(|(k, c)| (render(k), c.name())).collect())
                .unwrap_or_default(),
            _ => self
                .actions
                .get(context.name())
                .map(|b| b.entries().map(|(k, a)| (render(k), a.name())).collect())
                .unwrap_or_default(),
        };
        lines.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)));
        let mut merged: Vec<(String, &'static str)> = Vec::new();
        for (keys, name) in lines {
            match merged.last_mut() {
                Some((existing, last)) if *last == name => {
                    existing.push_str(", ");
                    existing.push_str(&keys);
                }
                _ => merged.push((keys, name)),
            }
        }
        merged
    }

    fn set(&mut self, context: Context, name: &str, keys: &[String]) -> Result<(), String> {
        let sequences = keys
            .iter()
            .map(|k| parse_sequence(k))
            .collect::<Result<Vec<_>, _>>()?;
        match context {
            Context::Normal | Context::NormalObject => {
                let command = NormalCommand::from_name(name)
                    .ok_or_else(|| format!("unknown normal mode command {name:?}"))?;
                let bindings = self.normal.entry(context.name()).or_default();
                bindings.unbind_target(&command);
                for sequence in sequences {
                    bindings.bind(sequence, command);
                }
            }
            _ => {
                let action =
                    Action::from_name(name).ok_or_else(|| format!("unknown action {name:?}"))?;
                let bindings = self.actions.entry(context.name()).or_default();
                bindings.unbind_target(&action);
                for sequence in sequences {
                    bindings.bind(sequence, action);
                }
            }
        }
        Ok(())
    }
}

fn held_with_ctrl_or_alt(chord: &KeyChord) -> bool {
    chord
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

fn render(keys: &[KeyChord]) -> String {
    keys.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str) -> Vec<KeyChord> {
        parse_sequence(text).unwrap()
    }

    #[test]
    fn defaults_are_valid_and_reachable() {
        let keymap = Keymap::defaults();
        assert_eq!(
            keymap.action(Context::Projects, &press("a")),
            Lookup::Matched(Action::AddProject)
        );
        assert_eq!(
            keymap.normal(Context::Normal, &press("g g")),
            Lookup::Matched(NormalCommand::Top)
        );
    }

    #[test]
    fn user_override_replaces_defaults_of_that_action() {
        let user = BTreeMap::from([(
            "projects".to_string(),
            BTreeMap::from([("add_project".to_string(), KeyBinding::One("n".into()))]),
        )]);

        let keymap = Keymap::from_config(&user).unwrap();

        assert_eq!(
            keymap.action(Context::Projects, &press("a")),
            Lookup::NoMatch
        );
        assert_eq!(
            keymap.action(Context::Projects, &press("n")),
            Lookup::Matched(Action::AddProject)
        );
    }

    #[test]
    fn reports_every_invalid_entry() {
        let user = BTreeMap::from([
            (
                "projects".to_string(),
                BTreeMap::from([
                    ("nope".to_string(), KeyBinding::One("x".into())),
                    ("add_project".to_string(), KeyBinding::One("hyper+x".into())),
                ]),
            ),
            ("nowhere".to_string(), BTreeMap::new()),
        ]);

        let errors = Keymap::from_config(&user).unwrap_err();

        assert_eq!(errors.len(), 3);
    }

    #[test]
    fn action_keys_lists_every_alternative_in_order() {
        let keymap = Keymap::defaults();

        assert_eq!(
            keymap.action_keys(Context::Global, Action::MoveDown),
            ["j", "down"]
        );
        assert_eq!(
            keymap.action_keys(Context::Projects, Action::AddProject),
            ["a"]
        );
        assert!(
            keymap
                .action_keys(Context::Projects, Action::Quit)
                .is_empty()
        );
    }

    #[test]
    fn describe_merges_the_keys_of_each_action_sorted_by_name() {
        let keymap = Keymap::defaults();

        assert_eq!(
            keymap.describe(Context::Projects),
            [
                ("a".to_string(), "add_project"),
                ("f".to_string(), "attention_filter"),
                ("d".to_string(), "delete_project"),
                ("enter".to_string(), "select"),
            ]
        );
        assert!(
            keymap
                .describe(Context::Normal)
                .contains(&("g g".to_string(), "top"))
        );
        assert!(
            keymap
                .describe(Context::NormalObject)
                .contains(&("(, ), b".to_string(), "paren"))
        );
    }

    #[test]
    fn keys_with_ctrl_in_another_layout_act_as_the_latin_keys() {
        let keymap = Keymap::defaults();

        assert_eq!(
            keymap.action(Context::Session, &press("ctrl+.")),
            Lookup::Matched(Action::ToggleTerminal)
        );
        assert_eq!(keymap.action(Context::Global, &press("о")), Lookup::NoMatch);
        assert_eq!(
            keymap.action(Context::Global, &press("j")),
            Lookup::Matched(Action::MoveDown)
        );
    }

    #[test]
    fn empty_list_unbinds_an_action() {
        let user = BTreeMap::from([(
            "global".to_string(),
            BTreeMap::from([("quit".to_string(), KeyBinding::Many(Vec::new()))]),
        )]);

        let keymap = Keymap::from_config(&user).unwrap();

        assert_eq!(keymap.action(Context::Global, &press("q")), Lookup::NoMatch);
    }

    #[test]
    fn normal_mode_contexts_take_its_command_names() {
        let user = BTreeMap::from([(
            "normal".to_string(),
            BTreeMap::from([("yank".to_string(), KeyBinding::One("Y".into()))]),
        )]);

        let keymap = Keymap::from_config(&user).unwrap();

        assert_eq!(
            keymap.normal(Context::Normal, &press("Y")),
            Lookup::Matched(NormalCommand::Yank)
        );
        assert_eq!(keymap.normal(Context::Normal, &press("y")), Lookup::NoMatch);
        assert!(
            Keymap::from_config(&BTreeMap::from([(
                "normal".to_string(),
                BTreeMap::from([("quit".to_string(), KeyBinding::One("x".into()))]),
            )]))
            .is_err()
        );
    }
}
