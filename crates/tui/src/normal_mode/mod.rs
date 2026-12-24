//! Vim-like normal mode over a terminal history: motions, text objects,
//! visual selection, search, jumps, hints and quoting. Pure logic, no rendering.

mod grid;
mod hints;
mod jump;
mod link;
mod machine;
mod motion;
mod pos;
mod quote;
mod search;
mod selection;
mod text_object;
mod viewport;

pub use grid::Grid;
pub use hints::{Hint, find as find_hints, target_at};
pub use jump::{JumpTarget, jump_targets};
pub use link::link_target;
pub use machine::{Effect, NormalMode, Token};
pub use motion::{Motion, apply as apply_motion};
pub use pos::Pos;
pub use quote::quote;
pub use search::{Direction, MatchStep, Search, find_next, matches_in};
pub use selection::{Selection, SelectionKind};
pub use text_object::{ObjectKind, Scope, select as select_object};
pub use viewport::Viewport;

/// Label letters in the order of the home row first, as typed in the Latin layout.
pub const LABELS: &str = "asdfghjklqwertyuiopzxcvbnm";
