use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::action::Action;
use crate::app::App;
use crate::keymap::Context;

const FLASH_FOR: Duration = Duration::from_secs(4);

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(flash) = app.flash.as_ref().filter(|f| f.at.elapsed() < FLASH_FOR) {
        let color = if flash.error {
            Color::Red
        } else {
            app.theme.done
        };
        frame.render_widget(
            Paragraph::new(Span::styled(flash.text.clone(), Style::default().fg(color))),
            area,
        );
        return;
    }
    let context = app.current_context();
    let mut spans = Vec::new();
    for (action, label) in hints(context) {
        let keys = app
            .keymap
            .action_keys(hint_context(context, *action), *action);
        if let Some(key) = keys.first() {
            spans.push(Span::styled(
                key.clone(),
                Style::default().fg(app.theme.hint),
            ));
            spans.push(Span::raw(format!(" {label}  ")));
        }
    }
    if context == Context::Normal {
        spans.push(Span::raw(
            "y yank  > quote  s jump  f hints  / search  v visual  esc back  f1 all keys",
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn hint_context(context: Context, action: Action) -> Context {
    match action {
        Action::Help if matches!(context, Context::Session | Context::Terminal) => context,
        Action::Help
        | Action::Search
        | Action::OpenEditor
        | Action::OpenRepository
        | Action::OpenMergeRequest
        | Action::OpenGitUi
        | Action::RemoteControl
        | Action::Quit => Context::Global,
        _ => context,
    }
}

fn hints(context: Context) -> &'static [(Action, &'static str)] {
    match context {
        Context::Projects => &[
            (Action::AddProject, "add"),
            (Action::DeleteProject, "remove"),
            (Action::AttentionFilter, "needs-you"),
            (Action::Search, "search"),
            (Action::OpenEditor, "editor"),
            (Action::OpenRepository, "repo"),
            (Action::OpenMergeRequest, "MR/PR"),
            (Action::OpenGitUi, "lazygit"),
            (Action::RemoteControl, "remote"),
            (Action::Help, "help"),
            (Action::Quit, "quit"),
        ],
        Context::Sessions => &[
            (Action::Select, "open"),
            (Action::NewSession, "new"),
            (Action::DeleteSession, "delete"),
            (Action::CloseSession, "close"),
            (Action::AttentionFilter, "needs-you"),
            (Action::Search, "search"),
            (Action::RemoteControl, "remote"),
            (Action::Help, "help"),
        ],
        Context::Session => &[
            (Action::NormalMode, "normal mode"),
            (Action::ToggleTerminal, "terminal"),
            (Action::Help, "help"),
        ],
        Context::Terminal => &[
            (Action::NormalMode, "normal mode"),
            (Action::ToggleTerminal, "hide terminal"),
            (Action::Help, "help"),
        ],
        _ => &[],
    }
}
