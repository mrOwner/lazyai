/// Terminal emulators (and multiplexers) lazyai knows how to open tabs and windows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalKind {
    Tmux,
    Kitty,
    Wezterm,
    Ghostty,
    Iterm,
    AppleTerminal,
    Alacritty,
}

impl TerminalKind {
    /// The `[launchers.<key>]` name of this terminal in the config.
    pub fn config_key(self) -> &'static str {
        match self {
            TerminalKind::Tmux => "tmux",
            TerminalKind::Kitty => "kitty",
            TerminalKind::Wezterm => "wezterm",
            TerminalKind::Ghostty => "ghostty",
            TerminalKind::Iterm => "iterm",
            TerminalKind::AppleTerminal => "apple_terminal",
            TerminalKind::Alacritty => "alacritty",
        }
    }
}

/// Finds the terminal lazyai runs in from environment variables. A tmux
/// session wins over the emulator hosting it.
pub fn detect(env: &impl Fn(&str) -> Option<String>) -> Option<TerminalKind> {
    let set = |key: &str| env(key).is_some_and(|value| !value.is_empty());
    if set("TMUX") {
        return Some(TerminalKind::Tmux);
    }
    if set("KITTY_WINDOW_ID") {
        return Some(TerminalKind::Kitty);
    }
    if set("WEZTERM_PANE") {
        return Some(TerminalKind::Wezterm);
    }
    match env("TERM_PROGRAM").as_deref() {
        Some("ghostty") => return Some(TerminalKind::Ghostty),
        Some("iTerm.app") => return Some(TerminalKind::Iterm),
        Some("Apple_Terminal") => return Some(TerminalKind::AppleTerminal),
        _ => {}
    }
    set("ALACRITTY_WINDOW_ID").then_some(TerminalKind::Alacritty)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detect_with(vars: &[(&str, &str)]) -> Option<TerminalKind> {
        detect(&|key: &str| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn tmux_wins_over_the_hosting_emulator() {
        assert_eq!(
            detect_with(&[("TMUX", "/tmp/t,1,0"), ("KITTY_WINDOW_ID", "1")]),
            Some(TerminalKind::Tmux)
        );
    }

    #[test]
    fn emulators_are_recognised() {
        assert_eq!(
            detect_with(&[("KITTY_WINDOW_ID", "3")]),
            Some(TerminalKind::Kitty)
        );
        assert_eq!(
            detect_with(&[("WEZTERM_PANE", "0")]),
            Some(TerminalKind::Wezterm)
        );
        assert_eq!(
            detect_with(&[("TERM_PROGRAM", "ghostty")]),
            Some(TerminalKind::Ghostty)
        );
        assert_eq!(
            detect_with(&[("TERM_PROGRAM", "iTerm.app")]),
            Some(TerminalKind::Iterm)
        );
        assert_eq!(
            detect_with(&[("TERM_PROGRAM", "Apple_Terminal")]),
            Some(TerminalKind::AppleTerminal)
        );
        assert_eq!(
            detect_with(&[("ALACRITTY_WINDOW_ID", "1")]),
            Some(TerminalKind::Alacritty)
        );
        assert_eq!(detect_with(&[("TMUX", "")]), None);
        assert_eq!(detect_with(&[]), None);
    }
}
