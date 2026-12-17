//! Terminal user interface of lazyai.

pub mod action;
mod app;
pub mod copy_mode;
mod copy_view;
mod event;
mod handlers;
pub mod input;
pub mod keymap;
mod named;
mod popup;
mod services;
pub mod state;
pub mod theme;
mod ui;

pub use app::run;
pub use event::UiEvent;
pub use named::Named;
pub use services::Services;
