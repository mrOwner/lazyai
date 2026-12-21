use app::config::ThemeConfig;
use domain::AgentStatus;
use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone)]
pub struct Theme {
    pub active_border: Color,
    pub inactive_border: Color,
    pub selected_bg: Color,
    pub in_progress: Color,
    pub done: Color,
    pub idle: Color,
    pub older_session: Color,
    pub needs_input: Color,
    pub normal_cursor: Color,
    pub selection: Color,
    pub hint: Color,
}

impl Theme {
    pub fn from_config(config: &ThemeConfig) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut color = |name: &str, value: &str| {
            parse_color(value).unwrap_or_else(|| {
                errors.push(format!("theme.{name}: unknown color {value:?}"));
                Color::Reset
            })
        };
        let theme = Self {
            active_border: color("active_border", &config.active_border),
            inactive_border: color("inactive_border", &config.inactive_border),
            selected_bg: color("selected_bg", &config.selected_bg),
            in_progress: color("in_progress", &config.in_progress),
            done: color("done", &config.done),
            idle: color("idle", &config.idle),
            older_session: color("older_session", &config.older_session),
            needs_input: color("needs_input", &config.needs_input),
            normal_cursor: color("normal_cursor", &config.normal_cursor),
            selection: color("selection", &config.selection),
            hint: color("hint", &config.hint),
        };
        if errors.is_empty() {
            Ok(theme)
        } else {
            Err(errors)
        }
    }

    pub fn border(&self, active: bool) -> Style {
        let color = if active {
            self.active_border
        } else {
            self.inactive_border
        };
        let style = Style::default().fg(color);
        if active {
            style.add_modifier(Modifier::BOLD)
        } else {
            style
        }
    }

    pub fn status_color(&self, status: AgentStatus) -> Color {
        match status {
            AgentStatus::Idle => self.idle,
            AgentStatus::Done => self.done,
            AgentStatus::InProgress => self.in_progress,
            AgentStatus::NeedsInput => self.needs_input,
        }
    }
}

pub fn parse_color(value: &str) -> Option<Color> {
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() != 6 {
            return None;
        }
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        return Some(Color::Rgb(channel(0)?, channel(2)?, channel(4)?));
    }
    if let Ok(index) = value.parse::<u8>() {
        return Some(Color::Indexed(index));
    }
    value.parse::<Color>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_hex_and_indexes() {
        assert_eq!(parse_color("green"), Some(Color::Green));
        assert_eq!(parse_color("#ff0080"), Some(Color::Rgb(255, 0, 128)));
        assert_eq!(parse_color("214"), Some(Color::Indexed(214)));
        assert_eq!(parse_color("#ff00"), None);
    }

    #[test]
    fn default_theme_is_valid() {
        assert!(Theme::from_config(&ThemeConfig::default()).is_ok());
    }
}
