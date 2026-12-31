//! The install lock's note: what an installer is changing.
//!
//! ```text
//! ovol-lock 2
//! all            (the whole volume)  or one line per content ID:
//! id <content id>
//! ```

use super::Error;
use crate::models::container::key::valid_id;
use crate::models::container::volume::{LOCK_NOTE_HEAD, LockNote};

/// The note's text.
pub(crate) fn note_text(n: &LockNote) -> String {
    let mut s = format!("{LOCK_NOTE_HEAD}\n");
    if n.whole {
        s.push_str("all\n");
    }
    for id in &n.ids {
        s.push_str(&format!("id {id}\n"));
    }
    s
}

/// The note in `text`.
pub(crate) fn parse_note(text: &str) -> Result<LockNote, Error> {
    let mut lines = text.lines();
    if lines.next() != Some(LOCK_NOTE_HEAD) {
        return Err(Error("install lock: not an OVol v2 lock note".into()));
    }
    let mut n = LockNote::default();
    for l in lines.filter(|l| !l.is_empty()) {
        match l.split_once(' ') {
            None if l == "all" => n.whole = true,
            Some(("id", id)) if valid_id(id) => n.ids.push(id.to_string()),
            _ => return Err(Error(format!("install lock: line {l:?}"))),
        }
    }
    Ok(n)
}
