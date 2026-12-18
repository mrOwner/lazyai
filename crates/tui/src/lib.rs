//! Terminal user interface of lazyai.

pub mod action;
mod app;
mod event;
mod handlers;
pub mod input;
pub mod keymap;
mod named;
pub mod normal_mode;
mod normal_view;
mod popup;
mod services;
pub mod state;
pub mod theme;
mod ui;

pub use app::run;
pub use event::UiEvent;
pub use named::Named;
pub use services::Services;
