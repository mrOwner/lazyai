use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use crate::normal_mode::{Direction, Pos, matches_in};
use crate::normal_view::NormalView;
use crate::theme::Theme;
use crate::ui::screen::paint_rows;

/// Normal mode: the frozen history at the viewport, with selection, search
/// matches, cursor, and hint and jump labels on top.
pub fn draw(buffer: &mut Buffer, area: Rect, view: &NormalView, theme: &Theme) {
    let viewport = view.machine.viewport();
    let top = viewport.top;
    let bottom = (top + area.height as usize).min(view.history.rows.len());
    let rows = view.history.rows[top.min(bottom)..bottom]
        .iter()
        .map(Vec::as_slice);
    paint_rows(buffer, area, rows);

    let at = |pos: Pos| -> Option<Position> {
        let row = u16::try_from(pos.row.checked_sub(top)?).ok()?;
        let col = u16::try_from(pos.col).ok()?;
        (row < area.height && col < area.width).then(|| Position::new(area.x + col, area.y + row))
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
    if let Some(picker) = &view.jump {
        for target in &picker.targets {
            for offset in 0..target.len {
                paint(
                    Pos::new(target.pos.row, target.pos.col + offset),
                    Style::default().bg(theme.selection),
                );
            }
        }
    }
    paint(
        view.machine.cursor(),
        Style::default().bg(theme.normal_cursor).fg(Color::Black),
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
                    cell.set_char(ch).set_style(label_style(if typed {
                        theme.selection
                    } else {
                        theme.hint
                    }));
                }
            }
        }
    }

    if let Some(picker) = &view.jump {
        for target in &picker.targets {
            let after = Pos::new(target.pos.row, target.pos.col + target.len);
            if let (Some(label), Some(cell)) =
                (target.label, at(after).and_then(|p| buffer.cell_mut(p)))
            {
                cell.set_char(picker.layout.localize(label))
                    .set_style(label_style(theme.hint));
            }
        }
        prompt_line(
            buffer,
            area,
            &format!("jump: {}▏", picker.input.text()),
            theme,
        );
    }

    if let Some(prompt) = &view.search {
        let text = format!(
            "{}{}▏",
            match prompt.direction {
                Direction::Forward => '/',
                Direction::Backward => '?',
            },
            prompt.input.text()
        );
        prompt_line(buffer, area, &text, theme);
    }
}

fn label_style(background: Color) -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(background)
        .add_modifier(Modifier::BOLD)
}

fn prompt_line(buffer: &mut Buffer, area: Rect, text: &str, theme: &Theme) {
    let y = area.y + area.height.saturating_sub(1);
    buffer.set_stringn(
        area.x,
        y,
        format!("{text:<width$}", width = area.width as usize),
        area.width as usize,
        Style::default().bg(theme.selected_bg),
    );
}
