//! v2 keys and the naming rules every platform shares.

/// An entry's key: the content ID, the kind's tag (raw, so a kind this build does not know is kept) and a sub
/// number. Ordered by ID, then kind, then sub: the order of a file's TOC and of the index's rows.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    /// The content ID: the stable name.
    pub id: String,
    /// The kind's tag ([`super::kind::Kind::tag`]).
    pub kind: u32,
    /// The sub number (a cell's number, a source file's number; 0 otherwise).
    pub sub: u32,
}

/// The longest content ID or path, in bytes (well under Windows' 260-character path limit).
pub const MAX_NAME: usize = 160;

/// Names Windows reserves for devices, as a whole name or before a dot.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

fn part_ok(p: &str, dot: bool) -> bool {
    let b = p.as_bytes();
    let allowed =
        |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_' | b'~') || (dot && c == b'.');
    // `~` only before a letter: never Windows' short-name pattern (`NAME~1`)
    let tilde_ok = |(i, &c): (usize, &u8)| c != b'~' || b.get(i + 1).is_some_and(u8::is_ascii_lowercase);
    !p.is_empty()
        && b.iter().all(|&c| allowed(c))
        && b.iter().enumerate().all(tilde_ok)
        && !p.starts_with('.')
        && !p.ends_with('.')
        && !RESERVED.contains(&p.split('.').next().unwrap_or(p))
}

/// A content ID every platform stores the same: lowercase ASCII letters, digits, `-`, `_` and `~` before a letter
/// (`gt2-a222n~aspec`), at most [`MAX_NAME`] bytes, not a reserved device name.
pub(crate) fn valid_id(id: &str) -> bool {
    id.len() <= MAX_NAME && part_ok(id, false)
}

/// A path inside a volume every platform stores the same: [`valid_id`]'s characters plus `.` within a part, parts
/// joined by `/`, at most [`MAX_NAME`] bytes.
pub(crate) fn valid_path(path: &str) -> bool {
    path.len() <= MAX_NAME && path.split('/').all(|p| part_ok(p, true))
}

#[cfg(test)]
mod tests;
