use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};

use crate::app::App;
use crate::keymap::Context;
use crate::popup::Popup;

pub fn draw(frame: &mut Frame, app: &App) {
    let Some(popup) = &app.popup else {
        return;
    };
    let theme = &app.theme;
    match popup {
        Popup::AddProject(popup) => {
            let paths = &popup.candidates.paths;
            let height = lines(paths.len()).clamp(1, 12) + 4;
            let area = centered(frame.area(), 70, height);
            frame.render_widget(Clear, area);
            let title = if popup.candidates.from_recent {
                " Add project · type to search recent · / or ~ for a path · enter add "
            } else {
                " Add project · tab complete · enter add "
            };
            let block = Block::bordered()
                .title(title)
                .border_style(theme.border(true));
            let inner = block.inner(area);
            frame.render_widget(block, area);
            let [field, list] =
                Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(inner);
            frame.render_widget(Paragraph::new(format!("{}▏", popup.input.text())), field);
            let items: Vec<ListItem> = paths.iter().map(|c| ListItem::new(c.as_str())).collect();
            let mut state = ListState::default().with_selected(popup.selected);
            frame.render_stateful_widget(
                List::new(items).highlight_style(Style::default().bg(theme.selected_bg)),
                list,
                &mut state,
            );
        }
        Popup::Confirm { title, message, .. } => {
            let area = centered(
                frame.area(),
                60,
                lines(message.lines().count()).saturating_add(4),
            );
            frame.render_widget(Clear, area);
            let text = format!("{message}\n\n[y] yes   [n] no");
            frame.render_widget(
                Paragraph::new(text).wrap(Wrap { trim: false }).block(
                    Block::bordered()
                        .title(format!(" {title} "))
                        .border_style(Style::default().fg(theme.needs_input)),
                ),
                area,
            );
        }
        Popup::ChooseEditor { names, selected } => {
            let area = centered(frame.area(), 40, lines(names.len()).saturating_add(2));
            frame.render_widget(Clear, area);
            let items: Vec<ListItem> = names.iter().map(|n| ListItem::new(n.as_str())).collect();
            let mut state = ListState::default().with_selected(Some(*selected));
            frame.render_stateful_widget(
                List::new(items)
                    .highlight_style(
                        Style::default()
                            .bg(theme.selected_bg)
                            .add_modifier(Modifier::BOLD),
                    )
                    .block(
                        Block::bordered()
                            .title(" Open in ")
                            .border_style(theme.border(true)),
                    ),
                area,
                &mut state,
            );
        }
        Popup::Help { context, scroll } => {
            let mut lines = section(app, *context);
            if !matches!(
                context,
                Context::Normal | Context::Session | Context::Terminal
            ) {
                lines.push(Line::default());
                lines.extend(section(app, Context::Global));
            }
            if *context == Context::Normal {
                lines.push(Line::default());
                lines.extend(section(app, Context::NormalObject));
            }
            let area = centered(frame.area(), 70, frame.area().height.saturating_sub(4));
            frame.render_widget(Clear, area);
            frame.render_widget(
                Paragraph::new(lines).scroll((*scroll, 0)).block(
                    Block::bordered()
                        .title(" Keys · esc close · ↑↓ scroll ")
                        .border_style(theme.border(true)),
                ),
                area,
            );
        }
    }
}

fn section(app: &App, context: Context) -> Vec<Line<'static>> {
    use crate::named::Named;
    let mut lines = vec![Line::from(Span::styled(
        context.name().to_string(),
        Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
    ))];
    for (keys, name) in app.keymap.describe(context) {
        lines.push(Line::from(vec![
            Span::styled(format!("  {keys:<14}"), Style::default().fg(app.theme.hint)),
            Span::raw(name.replace('_', " ")),
        ]));
    }
    lines
}

fn centered(area: Rect, width_percent: u16, height: u16) -> Rect {
    let [vertical] = Layout::vertical([Constraint::Length(height.min(area.height))])
        .flex(Flex::Center)
        .areas(area);
    let [rect] = Layout::horizontal([Constraint::Percentage(width_percent)])
        .flex(Flex::Center)
        .areas(vertical);
    rect
}

fn lines(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}
