use domain::{Cell, CellStyle, Color as TermColor, Screen};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

/// Paints a terminal screen into the buffer, clipped to `area`.
pub fn paint_screen(buffer: &mut Buffer, area: Rect, screen: &Screen) {
    paint_rows(buffer, area, screen.rows.iter().map(Vec::as_slice));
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
