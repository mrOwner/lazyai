use super::*;

impl NormalMode {
    pub(super) fn start_search(&mut self, forward: bool) -> Effect {
        self.count = None;
        Effect::StartSearch { forward }
    }

    pub(super) fn start_jump(&mut self) -> Effect {
        self.count = None;
        Effect::StartJump
    }

    /// Moves the cursor to a jump target; in a visual mode the selection follows.
    pub fn jump_to(&mut self, pos: Pos) {
        self.set_cursor(pos);
    }

    pub(super) fn repeat_match(&mut self, reverse: bool) {
        for _ in 0..self.take_count() {
            if !self.jump_to_match(reverse) {
                break;
            }
        }
    }

    pub(super) fn jump_to_match(&mut self, reverse: bool) -> bool {
        let Some(search) = &self.last_search else {
            return false;
        };
        match find_next(&self.grid, self.cursor, search, reverse) {
            Some(pos) => {
                self.set_cursor(pos);
                true
            }
            None => false,
        }
    }
}
