/// A list with a cursor, a search query and an optional extra filter.
#[derive(Debug, Clone)]
pub struct FilteredList<T> {
    items: Vec<T>,
    visible: Vec<usize>,
    selected: usize,
    pub query: String,
    pub attention_only: bool,
}

impl<T> Default for FilteredList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            visible: Vec::new(),
            selected: 0,
            query: String::new(),
            attention_only: false,
        }
    }
}

impl<T> FilteredList<T> {
    /// Replaces the items and keeps the cursor on the item `same` recognizes, if any.
    pub fn replace(&mut self, items: Vec<T>, same: impl Fn(&T, &T) -> bool) {
        let previous = self
            .selected()
            .map(|item| items.iter().position(|candidate| same(item, candidate)));
        self.items = items;
        self.visible = (0..self.items.len()).collect();
        self.selected = previous.flatten().unwrap_or(0);
    }

    /// Recomputes the visible items, keeping the selected item when it stays visible.
    pub fn refilter(&mut self, keep: impl Fn(&T) -> bool) {
        let selected_index = self.visible.get(self.selected).copied();
        self.visible = (0..self.items.len())
            .filter(|&i| keep(&self.items[i]))
            .collect();
        self.selected = selected_index
            .and_then(|index| self.visible.iter().position(|&i| i == index))
            .unwrap_or(0);
    }

    pub fn selected(&self) -> Option<&T> {
        self.visible.get(self.selected).map(|&i| &self.items[i])
    }

    pub fn selected_position(&self) -> Option<usize> {
        (!self.visible.is_empty()).then_some(self.selected)
    }

    pub fn visible(&self) -> impl Iterator<Item = &T> {
        self.visible.iter().map(|&i| &self.items[i])
    }

    pub fn all(&self) -> &[T] {
        &self.items
    }

    pub fn move_by(&mut self, delta: isize) {
        if self.visible.is_empty() {
            return;
        }
        let last = self.visible.len() - 1;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
    }

    pub fn move_to_start(&mut self) {
        self.selected = 0;
    }

    pub fn move_to_end(&mut self) {
        self.selected = self.visible.len().saturating_sub(1);
    }

    pub fn select_where(&mut self, predicate: impl Fn(&T) -> bool) {
        if let Some(position) = self.visible.iter().position(|&i| predicate(&self.items[i])) {
            self.selected = position;
        }
    }
}

/// Case-insensitive subsequence match, like fuzzy finders.
pub fn fuzzy_match(text: &str, query: &str) -> bool {
    let mut haystack = text.chars().flat_map(char::to_lowercase);
    query
        .chars()
        .flat_map(char::to_lowercase)
        .all(|q| haystack.any(|c| c == q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_match_is_case_insensitive_subsequence() {
        assert!(fuzzy_match("LazyAI", "lai"));
        assert!(fuzzy_match("anything", ""));
        assert!(!fuzzy_match("lazyai", "ail"));
    }

    #[test]
    fn refilter_keeps_selected_item_when_still_visible() {
        let mut list = FilteredList::default();
        list.replace(vec!["alpha", "beta", "gamma"], |a, b| a == b);
        list.move_by(2);

        list.refilter(|item| *item != "beta");

        assert_eq!(list.selected(), Some(&"gamma"));
        assert_eq!(list.visible().count(), 2);
    }

    #[test]
    fn selected_position_is_none_without_visible_items() {
        let mut list = FilteredList::default();
        assert_eq!(list.selected_position(), None);

        list.replace(vec!["alpha", "beta"], |a, b| a == b);
        list.refilter(|_| false);

        assert_eq!(list.selected_position(), None);
    }

    #[test]
    fn selected_position_follows_the_cursor_among_visible_items() {
        let mut list = FilteredList::default();
        list.replace(vec!["alpha", "beta", "gamma"], |a, b| a == b);
        assert_eq!(list.selected_position(), Some(0));

        list.move_by(2);

        assert_eq!(list.selected_position(), Some(2));
    }

    #[test]
    fn replace_follows_the_selected_item() {
        let mut list = FilteredList::default();
        list.replace(vec!["a", "b"], |x, y| x == y);
        list.move_by(1);

        list.replace(vec!["new", "a", "b"], |x, y| x == y);

        assert_eq!(list.selected(), Some(&"b"));
    }
}
