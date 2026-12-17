#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    PrimaryAttributes,
    SecondaryAttributes,
    Status,
    CursorPosition,
}

const QUERIES: &[(&[u8], Query)] = &[
    (b"\x1b[c", Query::PrimaryAttributes),
    (b"\x1b[0c", Query::PrimaryAttributes),
    (b"\x1b[>c", Query::SecondaryAttributes),
    (b"\x1b[>0c", Query::SecondaryAttributes),
    (b"\x1b[5n", Query::Status),
    (b"\x1b[6n", Query::CursorPosition),
];

/// Terminal queries in `output`, each with the offset just past it.
pub fn find(output: &[u8]) -> Vec<(usize, Query)> {
    let mut found = Vec::new();
    for start in memchr_all(output) {
        if let Some((sequence, query)) = QUERIES
            .iter()
            .find(|(sequence, _)| output[start..].starts_with(sequence))
        {
            found.push((start + sequence.len(), *query));
        }
    }
    found
}

/// The reply a VT220-class terminal sends; `cursor` is the zero-based row and column.
pub fn reply(query: Query, cursor: (u16, u16)) -> Vec<u8> {
    match query {
        Query::PrimaryAttributes => b"\x1b[?62;22c".to_vec(),
        Query::SecondaryAttributes => b"\x1b[>1;10;0c".to_vec(),
        Query::Status => b"\x1b[0n".to_vec(),
        Query::CursorPosition => format!("\x1b[{};{}R", cursor.0 + 1, cursor.1 + 1).into_bytes(),
    }
}

fn memchr_all(output: &[u8]) -> impl Iterator<Item = usize> + '_ {
    output
        .iter()
        .enumerate()
        .filter(|&(_, &byte)| byte == 0x1b)
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_query_with_its_end() {
        let output = b"a\x1b[cb\x1b[0c\x1b[>c\x1b[>0c\x1b[5n\x1b[6n\x1b[31m";
        assert_eq!(
            find(output),
            [
                (4, Query::PrimaryAttributes),
                (9, Query::PrimaryAttributes),
                (13, Query::SecondaryAttributes),
                (18, Query::SecondaryAttributes),
                (22, Query::Status),
                (26, Query::CursorPosition),
            ]
        );
        assert!(find(b"\x1b[1c\x1b[?u plain").is_empty());
    }

    #[test]
    fn replies_like_a_vt220() {
        assert_eq!(reply(Query::PrimaryAttributes, (0, 0)), b"\x1b[?62;22c");
        assert_eq!(reply(Query::SecondaryAttributes, (0, 0)), b"\x1b[>1;10;0c");
        assert_eq!(reply(Query::Status, (0, 0)), b"\x1b[0n");
        assert_eq!(reply(Query::CursorPosition, (4, 9)), b"\x1b[5;10R");
    }
}
