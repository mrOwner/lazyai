use domain::ports::EditorPlacement;

use super::detector::TerminalKind;

/// Built-in commands that open `{cmd}` in a new tab or window of `terminal`.
pub fn preset(terminal: TerminalKind, placement: EditorPlacement) -> Vec<String> {
    let tab = placement != EditorPlacement::Window;
    let argv: Vec<&str> = match terminal {
        TerminalKind::Tmux if tab => vec!["tmux", "new-window", "-c", "{cwd}", "{cmd}"],
        TerminalKind::Tmux => vec!["tmux", "split-window", "-h", "-c", "{cwd}", "{cmd}"],
        TerminalKind::Kitty => vec![
            "kitty",
            "@",
            "launch",
            if tab {
                "--type=tab"
            } else {
                "--type=os-window"
            },
            "--cwd={cwd}",
            "{cmd}",
        ],
        TerminalKind::Wezterm if tab => {
            vec!["wezterm", "cli", "spawn", "--cwd", "{cwd}", "--", "{cmd}"]
        }
        TerminalKind::Wezterm => vec![
            "wezterm",
            "cli",
            "spawn",
            "--new-window",
            "--cwd",
            "{cwd}",
            "--",
            "{cmd}",
        ],
        TerminalKind::Ghostty if cfg!(target_os = "macos") => vec![
            "open",
            "-na",
            "Ghostty",
            "--args",
            "--working-directory={cwd}",
            "-e",
            "{cmd}",
        ],
        TerminalKind::Ghostty => vec!["ghostty", "--working-directory={cwd}", "-e", "{cmd}"],
        TerminalKind::Iterm if tab => vec![
            "osascript",
            "-e",
            "tell application \"iTerm2\" to tell current window",
            "-e",
            "create tab with default profile",
            "-e",
            "tell current session to write text \"{line_as}\"",
            "-e",
            "end tell",
        ],
        TerminalKind::Iterm => vec![
            "osascript",
            "-e",
            "tell application \"iTerm2\"",
            "-e",
            "set newWindow to (create window with default profile)",
            "-e",
            "tell current session of newWindow to write text \"{line_as}\"",
            "-e",
            "end tell",
        ],
        TerminalKind::AppleTerminal => vec![
            "osascript",
            "-e",
            "tell application \"Terminal\" to do script \"{line_as}\"",
            "-e",
            "tell application \"Terminal\" to activate",
        ],
        TerminalKind::Alacritty => vec!["alacritty", "--working-directory", "{cwd}", "-e", "{cmd}"],
    };
    argv.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_runs_the_command() {
        let terminals = [
            TerminalKind::Tmux,
            TerminalKind::Kitty,
            TerminalKind::Wezterm,
            TerminalKind::Ghostty,
            TerminalKind::Iterm,
            TerminalKind::AppleTerminal,
            TerminalKind::Alacritty,
        ];
        for terminal in terminals {
            for placement in [EditorPlacement::Tab, EditorPlacement::Window] {
                let argv = preset(terminal, placement);
                assert!(
                    argv.iter().any(|a| a == "{cmd}" || a.contains("{line_as}")),
                    "{terminal:?} {placement:?}"
                );
            }
        }
    }

    #[test]
    fn tab_and_window_presets_differ_where_the_terminal_supports_both() {
        let tab = |t| preset(t, EditorPlacement::Tab);
        let window = |t| preset(t, EditorPlacement::Window);

        assert_eq!(tab(TerminalKind::Tmux)[1], "new-window");
        assert_eq!(window(TerminalKind::Tmux)[1], "split-window");
        assert!(tab(TerminalKind::Kitty).contains(&"--type=tab".to_string()));
        assert!(window(TerminalKind::Kitty).contains(&"--type=os-window".to_string()));
        assert!(!tab(TerminalKind::Wezterm).contains(&"--new-window".to_string()));
        assert!(window(TerminalKind::Wezterm).contains(&"--new-window".to_string()));
        assert!(
            tab(TerminalKind::Iterm)
                .iter()
                .any(|a| a.contains("create tab"))
        );
        assert!(
            window(TerminalKind::Iterm)
                .iter()
                .any(|a| a.contains("create window"))
        );
        assert_eq!(
            preset(TerminalKind::Tmux, EditorPlacement::Embedded),
            tab(TerminalKind::Tmux)
        );
    }

    #[test]
    fn ghostty_is_started_the_way_the_platform_allows() {
        let argv = preset(TerminalKind::Ghostty, EditorPlacement::Window);
        if cfg!(target_os = "macos") {
            assert_eq!(&argv[..3], ["open", "-na", "Ghostty"]);
        } else {
            assert_eq!(argv[0], "ghostty");
        }
    }
}
