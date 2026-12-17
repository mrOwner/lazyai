use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use crate::copy_mode::{Pos, matches_in};
use crate::copy_view::CopyView;
use crate::theme::Theme;
use crate::ui::screen::paint_rows;

/// Copy mode: the frozen history at the viewport, with selection, search
/// matches, cursor and hint labels on top.
pub fn draw(buffer: &mut Buffer, area: Rect, view: &CopyView, theme: &Theme) {
    let viewport = view.machine.viewport();
    let top = viewport.top;
    let bottom = (top + area.height as usize).min(view.history.rows.len());
    let rows = view.history.rows[top.min(bottom)..bottom]
        .iter()
        .map(Vec::as_slice);
    paint_rows(buffer, area, rows);

    let at = |pos: Pos| -> Option<Position> {
        let row = pos.row.checked_sub(top)?;
        (row < area.height as usize && pos.col < area.width as usize)
            .then(|| Position::new(area.x + pos.col as u16, area.y + row as u16))
    };
    let mut paint = |pos: Pos, style: Style| {
        if let Some(cell) = at(pos).and_then(|p| buffer.cell_mut(p)) {
            cell.set_style(style);
        }
    };

    if let Some(selection) = view.machine.selection() {
        for row in top..bottom {
            for col in 0..area.width as usize {
                let pos = Pos::new(row, col);
                if selection.contains(pos) {
                    paint(pos, Style::default().bg(theme.selection));
                }
            }
        }
    }
    if let Some(search) = view.machine.search() {
        for (start, len) in matches_in(view.machine.grid(), top..bottom, search) {
            for offset in 0..len {
                paint(
                    Pos::new(start.row, start.col + offset),
                    Style::default().add_modifier(Modifier::REVERSED),
                );
            }
        }
    }
    paint(
        view.machine.cursor(),
        Style::default().bg(theme.copy_cursor).fg(Color::Black),
    );

    if let Some(picker) = &view.hints {
        for hint in &picker.hints {
            if !hint.label.starts_with(&picker.typed) {
                continue;
            }
            for (offset, ch) in hint.label.chars().enumerate() {
                let pos = Pos::new(hint.start.row, hint.start.col + offset);
                if let Some(cell) = at(pos).and_then(|p| buffer.cell_mut(p)) {
                    let typed = offset < picker.typed.chars().count();
                    cell.set_char(ch).set_style(
                        Style::default()
                            .fg(Color::Black)
                            .bg(if typed { theme.selection } else { theme.hint })
                            .add_modifier(Modifier::BOLD),
                    );
                }
            }
        }
    }

    if let Some(prompt) = &view.search {
        let y = area.y + area.height.saturating_sub(1);
        let text = format!(
            "{}{}▏",
            if prompt.forward { '/' } else { '?' },
            prompt.input.text()
        );
        buffer.set_stringn(
            area.x,
            y,
            format!("{text:<width$}", width = area.width as usize),
            area.width as usize,
            Style::default().bg(theme.selected_bg),
        );
    }
}
