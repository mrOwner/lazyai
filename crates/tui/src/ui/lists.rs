use std::time::{Duration, SystemTime};

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState};

use crate::app::{App, Focus};
use crate::ui::status_icon::status_icon;

const RECENT: Duration = Duration::from_secs(24 * 60 * 60);

pub fn draw_projects(frame: &mut Frame, area: Rect, app: &App) {
    let items: Vec<ListItem> = app
        .projects
        .visible()
        .map(|project| {
            let status = app.project_status(project);
            ListItem::new(Line::from(vec![
                status_icon(status, app.tick, &app.theme),
                Span::raw(" "),
                Span::raw(project.name.clone()),
                Span::styled(
                    app.branches
                        .get(&project.id)
                        .map(|branch| format!("  {branch}"))
                        .unwrap_or_default(),
                    Style::default().fg(app.theme.idle),
                ),
            ]))
        })
        .collect();
    let title = title(
        "[1] Projects",
        &app.projects.query,
        app.projects.attention_only,
        app.search
            .as_ref()
            .is_some_and(|s| s.target == Focus::Projects),
    );
    draw_list(
        frame,
        area,
        app,
        title,
        items,
        app.projects.selected_position(),
        Focus::Projects,
    );
}

pub fn draw_sessions(frame: &mut Frame, area: Rect, app: &App) {
    let now = SystemTime::now();
    let items: Vec<ListItem> = app
        .sessions
        .visible()
        .map(|entry| {
            let icon = if entry.running {
                status_icon(app.session_status(&entry.session), app.tick, &app.theme)
            } else {
                Span::raw(" ")
            };
            let age = now
                .duration_since(entry.session.updated_at)
                .unwrap_or_default();
            let active = app
                .active
                .as_ref()
                .is_some_and(|a| a.id == entry.session.id);
            let mut title_style = Style::default();
            if age >= RECENT {
                title_style = title_style.fg(app.theme.older_session);
            }
            if active {
                title_style = title_style.add_modifier(Modifier::BOLD);
            }
            ListItem::new(Line::from(vec![
                icon,
                Span::raw(" "),
                Span::styled(
                    format!("{:>3} ", short_duration(age)),
                    Style::default().fg(app.theme.idle),
                ),
                Span::styled(entry.session.title.clone(), title_style),
            ]))
        })
        .collect();
    let title = title(
        "[2] Sessions",
        &app.sessions.query,
        app.sessions.attention_only,
        app.search
            .as_ref()
            .is_some_and(|s| s.target == Focus::Sessions),
    );
    draw_list(
        frame,
        area,
        app,
        title,
        items,
        app.sessions.selected_position(),
        Focus::Sessions,
    );
}

fn draw_list(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    title: Line<'static>,
    items: Vec<ListItem>,
    selected: Option<usize>,
    pane: Focus,
) {
    let active = app.focus == pane;
    let block = Block::bordered()
        .title(title)
        .border_style(app.theme.border(active));
    let highlight = if active {
        Style::default()
            .bg(app.theme.selected_bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(app.theme.selected_bg)
    };
    let list = List::new(items).block(block).highlight_style(highlight);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(list, area, &mut state);
}

fn title(name: &str, query: &str, attention_only: bool, searching: bool) -> Line<'static> {
    let mut spans = vec![Span::raw(format!(" {name} "))];
    if attention_only {
        spans.push(Span::styled(
            "[needs you] ",
            Style::default().add_modifier(Modifier::BOLD),
        ));
    }
    if searching || !query.is_empty() {
        spans.push(Span::raw(format!(
            "/{query}{} ",
            if searching { "▏" } else { "" }
        )));
    }
    Line::from(spans)
}

fn short_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    match seconds {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m", seconds / 60),
        3600..=86_399 => format!("{}h", seconds / 3600),
        86_400..=2_591_999 => format!("{}d", seconds / 86_400),
        _ => format!("{}mo", seconds / 2_592_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_duration_uses_the_largest_unit() {
        assert_eq!(short_duration(Duration::from_secs(5)), "now");
        assert_eq!(short_duration(Duration::from_secs(125)), "2m");
        assert_eq!(short_duration(Duration::from_secs(7200)), "2h");
        assert_eq!(short_duration(Duration::from_secs(3 * 86_400)), "3d");
    }
}
