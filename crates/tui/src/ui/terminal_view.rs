use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Block, Paragraph};

use crate::action::Action;
use crate::app::{App, Focus};
use crate::keymap::Context;
use crate::ui::layout::inner;
use crate::ui::normal_overlay;
use crate::ui::screen::paint_screen;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Focus::Terminal;
    let project = app
        .selected_project()
        .map(|p| p.path.display().to_string())
        .unwrap_or_default();
    let keys = app
        .keymap
        .action_keys(Context::Terminal, Action::ToggleTerminal)
        .join("/");
    let mode = app
        .normal_in(Focus::Terminal)
        .map(|view| format!("{} ", view.machine.status_line()))
        .unwrap_or_default();
    let block = Block::bordered()
        .title(format!(" Terminal · {project} {mode}"))
        .title_bottom(format!(" {keys} hide · ctrl+d exit "))
        .border_style(app.theme.border(focused));
    frame.render_widget(block, area);
    let content = inner(area);
    let Some(process) = app.terminal_process() else {
        frame.render_widget(
            Paragraph::new(format!(
                "No shell for this project. Press {keys} to start one."
            ))
            .style(Style::default().fg(app.theme.idle)),
            content,
        );
        return;
    };
    app.fit(process, content);
    if let Some(view) = app
        .normal
        .as_mut()
        .filter(|view| view.pane == Focus::Terminal)
    {
        view.machine.resize(content.height as usize);
        normal_overlay::draw(frame.buffer_mut(), content, view, &app.theme);
        return;
    }
    if let Some(screen) = app.services.host.screen(process) {
        paint_screen(frame.buffer_mut(), content, &screen);
        if focused
            && app.popup.is_none()
            && let Some((row, col)) = screen.cursor
        {
            frame.set_cursor_position(Position::new(content.x + col, content.y + row));
        }
    }
}

pub fn draw_embedded(frame: &mut Frame, app: &mut App) {
    let Some(process) = app.embedded else {
        return;
    };
    let area = frame.area();
    app.fit(process, area);
    if let Some(screen) = app.services.host.screen(process) {
        paint_screen(frame.buffer_mut(), area, &screen);
        if let Some((row, col)) = screen.cursor {
            frame.set_cursor_position(Position::new(area.x + col, area.y + row));
        }
    }
}
