//! A v2 content file: a header, entries 64-byte aligned in key order (identical stored bytes kept once), the TOC
//! at the end.
//!
//! ```text
//! 0x00  "OVOLFIL2"
//! 0x08  u32 format version (2)        0x0C  u32 entries
//! 0x10  u64 TOC offset                0x18  u64 TOC length
//! 0x20  u64 generation                0x28  u64 XXH3 of the TOC
//! 0x30  zeros to 0x80
//! TOC   per entry: u16 ID length, ID, u32 kind, u32 sub, u32 kind version, u64 offset, u64 length,
//!       u64 unpacked length, u64 XXH3 of the stored bytes, [u8; 32] SHA-256 of the unpacked bytes
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::entry::{Entry, Stored};
use super::key::Key;

/// The magic of a content file.
pub const FILE_MAGIC: &[u8; 8] = b"OVOLFIL2";

/// The format version.
pub(crate) const FORMAT_VERSION: u32 = 2;

/// The header's size.
pub(crate) const FILE_HEADER: usize = 0x80;

/// Every entry starts at a multiple of this.
pub(crate) const ALIGN: usize = 64;

/// A content file's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHeader {
    /// Entries in the TOC.
    pub entries: u32,
    /// Where the TOC starts.
    pub toc_offset: u64,
    /// The TOC's length.
    pub toc_len: u64,
    /// The file's generation: 1 when new, + 1 each time its bytes change.
    pub generation: u64,
    /// XXH3 of the TOC.
    pub toc_xxh3: u64,
}

/// A content file as read: its path, size, header and TOC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OvFile {
    /// Where it is.
    pub path: PathBuf,
    /// Its size.
    pub size: u64,
    /// Its header.
    pub header: FileHeader,
    /// Its TOC, in key order.
    pub entries: Vec<Entry>,
}

/// A content file to write: its entries by key (the map's order is the file's order).
pub type Contents = BTreeMap<Key, Stored>;
