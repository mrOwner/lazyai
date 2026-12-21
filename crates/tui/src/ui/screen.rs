use domain::ports::ProcessHost;
use domain::{Cell, CellStyle, Color as TermColor, ProcessId, Screen};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

/// Paints a terminal screen into the buffer, clipped to `area`.
pub fn paint_screen(buffer: &mut Buffer, area: Rect, screen: &Screen) {
    paint_rows(buffer, area, screen.rows.iter().map(Vec::as_slice));
}

/// The screen of `process` with the blank rows under its text filled from the
/// scrollback, so the text sits at the bottom of the pane.
pub fn bottom_anchored(host: &dyn ProcessHost, process: ProcessId) -> Option<Screen> {
    let screen = host.screen(process)?;
    match blank_rows_below(&screen) {
        0 => Some(screen),
        blank => host.scrolled_screen(process, blank),
    }
}

fn blank_rows_below(screen: &Screen) -> usize {
    let last_text = screen
        .rows
        .iter()
        .rposition(|row| row.iter().any(|cell| !cell.text.trim().is_empty()));
    let cursor = screen.cursor.map(|(row, _)| usize::from(row));
    last_text
        .max(cursor)
        .map_or(0, |row| screen.rows.len().saturating_sub(row + 1))
}

pub fn paint_rows<'a>(buffer: &mut Buffer, area: Rect, rows: impl Iterator<Item = &'a [Cell]>) {
    for (y, row) in rows.take(area.height as usize).enumerate() {
        for (x, cell) in row.iter().take(area.width as usize).enumerate() {
            let position = Position::new(area.x + x as u16, area.y + y as u16);
            if let Some(target) = buffer.cell_mut(position) {
                target.set_symbol(if cell.text.is_empty() {
                    " "
                } else {
                    &cell.text
                });
                target.set_style(style_of(&cell.style));
            }
        }
    }
}

pub fn style_of(style: &CellStyle) -> Style {
    let (mut fg, mut bg) = (color_of(style.fg), color_of(style.bg));
    if style.inverse {
        std::mem::swap(&mut fg, &mut bg);
        if fg == Color::Reset {
            fg = Color::Black;
        }
        if bg == Color::Reset {
            bg = Color::White;
        }
    }
    let mut result = Style::default().fg(fg).bg(bg);
    if style.bold {
        result = result.add_modifier(Modifier::BOLD);
    }
    if style.italic {
        result = result.add_modifier(Modifier::ITALIC);
    }
    if style.underline {
        result = result.add_modifier(Modifier::UNDERLINED);
    }
    result
}

fn color_of(color: TermColor) -> Color {
    match color {
        TermColor::Default => Color::Reset,
        TermColor::Indexed(index) => Color::Indexed(index),
        TermColor::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}
