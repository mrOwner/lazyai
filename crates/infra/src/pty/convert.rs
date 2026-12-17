use domain::{Cell, CellStyle, Color, Screen};

pub fn screen(source: &vt100::Screen) -> Screen {
    let (rows, cols) = source.size();
    let cursor = (!source.hide_cursor()).then(|| source.cursor_position());
    Screen {
        rows: (0..rows.get())
            .map(|row| row_cells(source, row, cols.get()))
            .collect(),
        cursor,
    }
}

pub fn row_cells(source: &vt100::Screen, row: u16, cols: u16) -> Vec<Cell> {
    (0..cols)
        .map(|col| source.cell(row, col).map(cell).unwrap_or_default())
        .collect()
}

fn cell(source: &vt100::Cell) -> Cell {
    Cell {
        text: if source.is_wide_continuation() {
            String::new()
        } else {
            source.contents().to_owned()
        },
        style: CellStyle {
            fg: color(source.fgcolor()),
            bg: color(source.bgcolor()),
            bold: source.bold(),
            italic: source.italic(),
            underline: source.underline(),
            inverse: source.inverse(),
        },
    }
}

fn color(source: vt100::Color) -> Color {
    match source {
        vt100::Color::Default => Color::Default,
        vt100::Color::Idx(index) => Color::Indexed(index),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}
