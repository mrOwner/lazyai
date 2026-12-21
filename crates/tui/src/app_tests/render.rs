use domain::TermSize;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

use super::harness::{Harness, embedded_editor, harness, harness_with_editors};

const WIDTH: u16 = 132;
const HEIGHT: u16 = 42;

fn render(h: &mut Harness) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
    terminal
        .draw(|frame| crate::ui::draw(frame, &mut h.app))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn screen(h: &mut Harness) -> String {
    let buffer = render(h);
    (0..HEIGHT)
        .map(|y| {
            (0..WIDTH)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn line_with<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?} in\n{text}"))
}

#[test]
fn panes_show_projects_sessions_and_a_placeholder() {
    let mut h = harness();

    let text = screen(&mut h);

    assert!(text.contains("[1] Projects"));
    assert!(text.contains("[2] Sessions"));
    assert!(text.contains("[3] Session"));
    assert!(line_with(&text, "alpha").contains("○ alpha  main"));
    assert!(!line_with(&text, "beta").contains("main"));
    assert!(text.contains("new talk"));
    assert!(text.contains("No running session."));
}

#[test]
fn project_icons_follow_the_session_status() {
    let mut h = harness();
    h.open_new_talk();
    h.press("ctrl+space q a ctrl+space q 1");

    h.hook("start", "s-new");
    let busy = screen(&mut h);
    assert!(
        ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]
            .iter()
            .any(|s| line_with(&busy, "alpha").contains(&format!("{s} alpha")))
    );

    h.hook("ask", "s-new");
    assert!(line_with(&screen(&mut h), " alpha").contains("? alpha"));

    h.hook("stop", "s-new");
    let buffer = render(&mut h);
    let icon = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .find(|&(x, y)| buffer[(x, y)].symbol() == "✓")
        .unwrap();
    assert_eq!(buffer[icon].fg, ratatui::style::Color::Green);
    let border = buffer[(0, 0)].style();
    assert_eq!(border.fg, Some(ratatui::style::Color::Green));
    assert!(border.add_modifier.contains(ratatui::style::Modifier::BOLD));
    assert_eq!(buffer[(0, HEIGHT - 2)].fg, ratatui::style::Color::DarkGray);
    let done = screen(&mut h);
    assert!(line_with(&done, " alpha").contains("✓ alpha"));
    assert!(line_with(&done, "new talk").contains("✓"));
}

#[test]
fn sessions_of_the_last_day_are_brighter_than_older_ones() {
    use std::time::{Duration, SystemTime};
    let mut h = harness();
    h.provider.store(domain::Session {
        id: domain::SessionId::new("s-fresh"),
        provider: domain::ProviderId::new("claude"),
        project_path: super::harness::ALPHA.into(),
        title: "fresh talk".into(),
        updated_at: SystemTime::now() - Duration::from_secs(23 * 60 * 60),
    });
    h.app.reload_sessions();

    let buffer = render(&mut h);
    let title_color = |title: &str| {
        let first = title.chars().next().unwrap().to_string();
        let (y, line) = (0..HEIGHT)
            .map(|y| {
                (
                    y,
                    (0..WIDTH)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>(),
                )
            })
            .find(|(_, line)| line.contains(title))
            .unwrap();
        let x = (0..WIDTH)
            .find(|&x| {
                buffer[(x, y)].symbol() == first
                    && line
                        .chars()
                        .skip(x as usize)
                        .collect::<String>()
                        .starts_with(title)
            })
            .unwrap();
        buffer[(x, y)].fg
    };

    assert_eq!(title_color("fresh talk"), ratatui::style::Color::Reset);
    assert_eq!(title_color("old talk"), ratatui::style::Color::Gray);
}

#[test]
fn filter_and_search_show_in_the_pane_title() {
    let mut h = harness();
    h.press("f");
    assert!(line_with(&screen(&mut h), "[1] Projects").contains("[needs you]"));

    h.press("f /");
    h.type_text("al");
    assert!(line_with(&screen(&mut h), "[1] Projects").contains("/al▏"));
}

#[test]
fn running_session_screen_is_drawn_inside_the_pane_and_sized_to_it() {
    let mut h = harness();
    h.host.set_history(&["hello from claude"]);
    let process = h.open_new_talk();

    let text = screen(&mut h);

    let line = line_with(&text, "hello from claude");
    assert!(line.contains("│hello from claude"));
    assert!(line_with(&text, "[3]").contains("new talk"));
    let pane = h.app.areas.session;
    assert_eq!(
        h.host.resized().last(),
        Some(&(
            process,
            TermSize {
                rows: pane.height,
                cols: pane.width
            }
        ))
    );
    let resizes = h.host.resized().len();
    render(&mut h);
    assert_eq!(h.host.resized().len(), resizes);
}

#[test]
fn normal_mode_shows_its_state_and_hint_labels() {
    let mut h = harness();
    h.host.set_history(&["see /tmp/file.txt now"]);
    h.open_new_talk();
    h.press("ctrl+space");
    assert!(line_with(&screen(&mut h), "[3]").contains("-- NORMAL --"));

    h.press("f");
    let label = h.app.normal.as_ref().unwrap().hints.as_ref().unwrap().hints[0]
        .label
        .clone();
    let text = screen(&mut h);
    assert!(line_with(&text, "see ").contains(&format!("see {label}")));

    h.press("esc /");
    h.type_text("fil");
    assert!(screen(&mut h).contains("/fil▏"));

    h.press("esc s");
    h.type_text("fi");
    let text = screen(&mut h);
    assert!(line_with(&text, "see ").contains("/tmp/fiae.txt"));
    assert!(text.contains("jump: fi▏"));
}

#[test]
fn status_bar_shows_key_hints_then_messages() {
    let mut h = harness();
    let hints = screen(&mut h);
    let last = hints.lines().last().unwrap();
    assert!(last.contains("a add"));
    assert!(last.contains("f needs-you"));
    assert!(last.contains("q quit"));

    h.press("2");
    assert!(screen(&mut h).lines().last().unwrap().contains("a new"));

    h.press("r");
    assert!(
        screen(&mut h)
            .lines()
            .last()
            .unwrap()
            .contains("open the session first")
    );

    h.app.flash = None;
    h.open_new_talk();
    let session = screen(&mut h);
    let last = session.lines().last().unwrap();
    assert!(last.contains("ctrl+space normal mode"));
    assert!(!last.contains("y yank"));
    h.press("ctrl+space");
    let copy = screen(&mut h);
    let last = copy.lines().last().unwrap();
    assert!(last.contains("y yank"));
    assert!(!last.contains("normal mode"));
}

#[test]
fn terminal_pane_shows_the_project_path_below_the_panes() {
    let mut h = harness();
    h.press("ctrl+/");

    let text = screen(&mut h);

    assert!(text.contains("Terminal · /w/alpha"));
    assert!(text.contains("ctrl+/ hide"));
    assert!(h.app.areas.terminal.height > 0);
    assert!(h.app.areas.terminal.y > h.app.areas.session.y);
}

#[test]
fn popups_render_their_content() {
    let mut h = harness();
    h.press("a");
    let recent = screen(&mut h);
    assert!(recent.contains("type to search recent"));
    assert!(recent.contains("/w/gamma"));
    assert!(recent.contains("/code/Delta-API"));

    h.type_text("~/");
    let add = screen(&mut h);
    assert!(add.contains("tab complete"));
    assert!(add.contains("~/▏"));
    assert!(add.contains("~/a/"));
    assert!(!add.contains("/w/gamma"));

    h.press("esc d");
    let confirm = screen(&mut h);
    assert!(confirm.contains("Remove alpha from lazyai?"));
    assert!(confirm.contains("[y] yes"));

    h.press("n ?");
    let help = screen(&mut h);
    assert!(help.contains("add project"));
    assert!(help.contains("focus left"));

    h.press("esc e");
    let editors = screen(&mut h);
    assert!(line_with(&editors, "Open in").contains("Open in"));
    assert!(editors.contains("vscode"));
}

#[test]
fn embedded_editor_takes_the_whole_screen() {
    let mut h = harness_with_editors(embedded_editor());
    h.host.set_history(&["editor buffer"]);
    h.press("e");

    let text = screen(&mut h);

    assert!(text.starts_with("editor buffer"));
    assert!(!text.contains("[1] Projects"));
}

#[test]
fn blank_rows_under_the_session_text_are_filled_from_the_scrollback() {
    let mut h = harness();
    h.host.set_scrollback(&["older answer"]);
    h.host.set_history(&["latest answer", "❯ prompt", "", ""]);
    h.open_new_talk();

    let text = screen(&mut h);

    let rows: Vec<&str> = text.lines().collect();
    let older = rows
        .iter()
        .position(|l| l.contains("older answer"))
        .unwrap();
    assert!(rows[older + 1].contains("latest answer"));
    assert!(rows[older + 2].contains("❯ prompt"));
}
