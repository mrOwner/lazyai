use crate::normal_mode::Pos;

/// The rows of the grid currently on screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewport {
    pub top: usize,
    pub height: usize,
}

impl Viewport {
    pub fn bottom(&self) -> usize {
        self.top + self.height.max(1)
    }

    pub fn scroll_to_contain(&mut self, pos: Pos) {
        let height = self.height.max(1);
        if pos.row < self.top {
            self.top = pos.row;
        } else if pos.row >= self.top + height {
            self.top = pos.row + 1 - height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_minimally_to_keep_the_cursor_visible() {
        let mut viewport = Viewport { top: 10, height: 5 };
        viewport.scroll_to_contain(Pos::new(12, 0));
        assert_eq!(viewport.top, 10);
        viewport.scroll_to_contain(Pos::new(20, 0));
        assert_eq!(viewport.top, 16);
        viewport.scroll_to_contain(Pos::new(3, 0));
        assert_eq!(viewport.top, 3);
    }

    #[test]
    fn bottom_is_exclusive_and_never_below_top() {
        assert_eq!(Viewport { top: 5, height: 10 }.bottom(), 15);
        assert_eq!(Viewport { top: 5, height: 0 }.bottom(), 6);
    }

    #[test]
    fn scroll_moves_only_as_far_as_needed() {
        let mut viewport = Viewport { top: 10, height: 5 };
        viewport.scroll_to_contain(Pos::new(14, 0));
        assert_eq!(viewport.top, 10);
        viewport.scroll_to_contain(Pos::new(15, 0));
        assert_eq!(viewport.top, 11);
        viewport.scroll_to_contain(Pos::new(11, 0));
        assert_eq!(viewport.top, 11);
        viewport.scroll_to_contain(Pos::new(3, 0));
        assert_eq!(viewport.top, 3);
    }
}
