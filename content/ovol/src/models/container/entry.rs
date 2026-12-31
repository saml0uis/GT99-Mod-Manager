//! v2 entries: one row of a content file's TOC (and, with a file number, of the index), one entry to write, and an
//! entry as read. Hashes: SHA-256 of the unpacked bytes is the content's identity; XXH3-64 of the stored bytes
//! is checked on every read.

use super::key::Key;

/// A TOC row: where an entry is in its file and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The key.
    pub key: Key,
    /// The kind's record version it was written at.
    pub kind_version: u32,
    /// Where the stored bytes (header + data) start in the file.
    pub offset: u64,
    /// The stored length.
    pub len: u64,
    /// The unpacked length.
    pub unpacked: u64,
    /// XXH3-64 of the stored bytes: the read check.
    pub xxh3: u64,
    /// SHA-256 of the unpacked bytes: the content's identity.
    pub sha_unpacked: [u8; 32],
}

/// An entry to write: its stored bytes (header + data) and what is known of its unpacked form.
#[derive(Clone, Debug)]
pub struct Stored {
    /// The kind's record version.
    pub kind_version: u32,
    /// The stored bytes, entry header first.
    pub bytes: Vec<u8>,
    /// The unpacked length.
    pub unpacked: u64,
    /// SHA-256 of the unpacked bytes.
    pub sha_unpacked: [u8; 32],
}

/// An entry as read: its row and its stored bytes (checked against the row's XXH3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The row.
    pub entry: Entry,
    /// The stored bytes.
    pub bytes: Vec<u8>,
}
