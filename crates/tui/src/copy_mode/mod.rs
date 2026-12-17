//! Vim-like copy mode over a terminal history: motions, text objects,
//! visual selection, search, hints and quoting. Pure logic, no rendering.

mod grid;
mod hints;
mod machine;
mod motion;
mod pos;
mod quote;
mod search;
mod selection;
mod text_object;
mod viewport;

pub use grid::Grid;
pub use hints::{Hint, find as find_hints};
pub use machine::{CopyMode, Effect, Token};
pub use motion::{Motion, apply as apply_motion};
pub use pos::Pos;
pub use quote::quote;
pub use search::{Search, find_next, matches_in};
pub use selection::{Selection, SelectionKind};
pub use text_object::{ObjectKind, Scope, select as select_object};
pub use viewport::Viewport;
