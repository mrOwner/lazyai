use super::KeyChord;

/// Result of looking up the keys pressed so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup<A> {
    Matched(A),
    Pending,
    NoMatch,
}

/// Key sequences of one context mapped to their targets.
#[derive(Debug, Clone)]
pub struct Bindings<A> {
    entries: Vec<(Vec<KeyChord>, A)>,
}

impl<A> Default for Bindings<A> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<A: Clone + PartialEq> Bindings<A> {
    pub fn bind(&mut self, sequence: Vec<KeyChord>, target: A) {
        self.entries.retain(|(keys, _)| keys != &sequence);
        self.entries.push((sequence, target));
    }

    pub fn unbind_target(&mut self, target: &A) {
        self.entries.retain(|(_, t)| t != target);
    }

    pub fn lookup(&self, pressed: &[KeyChord]) -> Lookup<A> {
        if let Some((_, target)) = self.entries.iter().find(|(keys, _)| keys == pressed) {
            return Lookup::Matched(target.clone());
        }
        if self
            .entries
            .iter()
            .any(|(keys, _)| keys.starts_with(pressed))
        {
            return Lookup::Pending;
        }
        Lookup::NoMatch
    }

    pub fn keys_for(&self, target: &A) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, t)| t == target)
            .map(|(keys, _)| {
                keys.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&[KeyChord], &A)> {
        self.entries.iter().map(|(k, a)| (k.as_slice(), a))
    }
}

pub fn parse_sequence(text: &str) -> Result<Vec<KeyChord>, String> {
    let trimmed = text.trim();
    if trimmed == " " || trimmed.is_empty() {
        return Err(format!("empty key binding: {text:?}"));
    }
    trimmed.split_whitespace().map(KeyChord::parse).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(text: &str) -> Vec<KeyChord> {
        parse_sequence(text).unwrap()
    }

    #[test]
    fn sequences_report_pending_until_complete() {
        let mut bindings = Bindings::default();
        bindings.bind(seq("g g"), "top");
        bindings.bind(seq("G"), "bottom");

        assert_eq!(bindings.lookup(&seq("g")), Lookup::Pending);
        assert_eq!(bindings.lookup(&seq("g g")), Lookup::Matched("top"));
        assert_eq!(bindings.lookup(&seq("G")), Lookup::Matched("bottom"));
        assert_eq!(bindings.lookup(&seq("x")), Lookup::NoMatch);
    }

    #[test]
    fn rebinding_a_sequence_replaces_the_old_target() {
        let mut bindings = Bindings::default();
        bindings.bind(seq("a"), "add");
        bindings.bind(seq("a"), "other");

        assert_eq!(bindings.lookup(&seq("a")), Lookup::Matched("other"));
        assert_eq!(bindings.keys_for(&"add"), Vec::<String>::new());
    }
}
