//! Adapters that implement the domain ports against the real world.

pub mod clipboard;
pub mod command_recent;
pub mod config_loader;
pub mod editors;
pub mod fs_directories;
pub mod git_forge;
pub mod git_head;
pub mod ipc;
pub mod keyboard_layout;
pub mod notifier;
pub mod opener;
pub mod paths;
pub mod project_store;
pub mod providers;
pub mod pty;
pub mod shell;
