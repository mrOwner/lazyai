use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::{App, Focus};
use crate::ui::layout::inner;
use crate::ui::normal_overlay;
use crate::ui::screen::{bottom_anchored, paint_screen};
use crate::ui::status_icon::status_icon;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Focus::Session;
    let mut title = vec![Span::raw(" [3] ")];
    if let Some(session) = app.shown_session() {
        title.push(status_icon(
            app.session_status(session),
            app.tick,
            &app.theme,
        ));
        title.push(Span::raw(format!(" {} ", session.title)));
    } else {
        title.push(Span::raw("Session "));
    }
    if let Some(view) = app.normal_in(Focus::Session) {
        title.push(Span::styled(
            format!(" {} ", view.machine.status_line()),
            Style::default()
                .fg(app.theme.normal_cursor)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let block = Block::bordered()
        .title(Line::from(title))
        .border_style(app.theme.border(focused));
    frame.render_widget(block, area);
    let content = inner(area);

    let Some(process) = app.shown_process() else {
        let hint = Paragraph::new(
            "No running session.\n\nSelect a session and press enter to resume it, or press a in the sessions pane to start a new one.",
        )
        .wrap(Wrap { trim: true })
        .style(Style::default().fg(app.theme.idle));
        frame.render_widget(hint, content);
        return;
    };
    app.fit(process, content);

    if let Some(view) = app
        .normal
        .as_mut()
        .filter(|view| view.pane == Focus::Session && view.process == process)
    {
        view.machine.resize(content.height as usize);
        normal_overlay::draw(frame.buffer_mut(), content, view, &app.theme);
        return;
    }
    if let Some(screen) = bottom_anchored(app.services.host.as_ref(), process) {
        paint_screen(frame.buffer_mut(), content, &screen);
        if focused
            && app.popup.is_none()
            && let Some((row, col)) = screen.cursor
        {
            frame.set_cursor_position(Position::new(content.x + col, content.y + row));
        }
    }
}
