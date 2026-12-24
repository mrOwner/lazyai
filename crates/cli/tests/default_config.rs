use std::collections::BTreeMap;

use app::config::Config;
use tui::Named;
use tui::keymap::{Context, Keymap};

const ASSET: &str = include_str!("../assets/default_config.toml");

fn uncommented() -> String {
    ASSET
        .lines()
        .map(|line| {
            let body = line.strip_prefix("# ").unwrap_or(line);
            let is_toml = body.starts_with('[')
                || body.split_once(" = ").is_some_and(|(key, _)| {
                    key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                });
            if line.starts_with("# ") && is_toml {
                body
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn commented_out_file_parses_to_the_defaults() {
    let as_is: Config = toml::from_str(ASSET).expect("asset parses as is");
    assert_eq!(as_is.keys.values().map(BTreeMap::len).sum::<usize>(), 0);

    let config: Config = toml::from_str(&uncommented()).expect("uncommented asset parses");
    assert_eq!(config.general, Config::default().general);
    assert_eq!(config.notifications, Config::default().notifications);
    assert_eq!(config.theme, Config::default().theme);
    assert_eq!(config.keyboard_layout, Config::default().keyboard_layout);
    assert_eq!(config.layout_keys, Config::default().layout_keys());
    assert!(as_is.layout_keys.is_empty());
    assert_eq!(config.git_ui, Config::default().git_ui);
}

#[test]
fn documented_key_bindings_match_the_built_in_ones() {
    let config: Config = toml::from_str(&uncommented()).expect("uncommented asset parses");
    let documented = Keymap::from_config(&config.keys).expect("documented keys are valid");
    let built_in = Keymap::defaults();
    for (_, context) in Context::ALL {
        assert_eq!(
            documented.describe(*context),
            built_in.describe(*context),
            "keys.{} differs from the built-in defaults",
            context.name()
        );
    }
    let documented_count: usize = config.keys.values().map(BTreeMap::len).sum();
    let built_in_count: usize = Context::ALL
        .iter()
        .map(|(_, c)| {
            let mut names: Vec<_> = built_in.describe(*c).into_iter().map(|(_, n)| n).collect();
            names.dedup();
            names.len()
        })
        .sum();
    assert_eq!(
        documented_count, built_in_count,
        "every built-in action is documented"
    );
}
