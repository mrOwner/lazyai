use domain::AgentStatus;
use ratatui::style::Style;
use ratatui::text::Span;

use crate::theme::Theme;

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn status_icon(status: AgentStatus, tick: usize, theme: &Theme) -> Span<'static> {
    let symbol = match status {
        AgentStatus::InProgress => SPINNER[tick % SPINNER.len()],
        AgentStatus::Done => "✓",
        AgentStatus::NeedsInput => "?",
        AgentStatus::Idle => "○",
    };
    Span::styled(symbol, Style::default().fg(theme.status_color(status)))
}
