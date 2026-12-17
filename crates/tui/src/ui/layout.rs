use ratatui::layout::{Constraint, Layout, Margin, Rect};

use crate::app::{App, Areas};

#[derive(Debug, Clone, Copy)]
pub struct Panes {
    pub projects: Rect,
    pub sessions: Rect,
    pub session: Rect,
    pub terminal: Option<Rect>,
    pub status: Rect,
}

pub fn panes(full: Rect, terminal_open: bool) -> Panes {
    let [main, status] = Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(full);
    let (top, terminal) = if terminal_open {
        let [top, bottom] =
            Layout::vertical([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(main);
        (top, Some(bottom))
    } else {
        (main, None)
    };
    let left_width = (top.width * 32 / 100).clamp(28.min(top.width), 50);
    let [left, session] =
        Layout::horizontal([Constraint::Length(left_width), Constraint::Min(10)]).areas(top);
    let [projects, sessions] =
        Layout::vertical([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(left);
    Panes {
        projects,
        sessions,
        session,
        terminal,
        status,
    }
}

pub fn areas(full: Rect, app: &App) -> Areas {
    let panes = panes(full, app.terminal_open);
    Areas {
        session: inner(panes.session),
        terminal: panes.terminal.map(inner).unwrap_or_default(),
        full,
    }
}

pub fn inner(area: Rect) -> Rect {
    area.inner(Margin::new(1, 1))
}
