pub mod layout;
mod lists;
mod normal_overlay;
mod popup;
mod screen;
mod session_view;
mod status_bar;
mod status_icon;
mod terminal_view;

use ratatui::Frame;

use crate::app::App;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let full = frame.area();
    app.areas = layout::areas(full, app);
    if app.embedded.is_some() {
        terminal_view::draw_embedded(frame, app);
        return;
    }
    let panes = layout::panes(full, app.terminal_open);
    lists::draw_projects(frame, panes.projects, app);
    lists::draw_sessions(frame, panes.sessions, app);
    session_view::draw(frame, panes.session, app);
    if let Some(area) = panes.terminal {
        terminal_view::draw(frame, area, app);
    }
    status_bar::draw(frame, panes.status, app);
    popup::draw(frame, app);
}
