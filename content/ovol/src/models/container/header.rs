//! The v2 entry header: the start of every stored entry, compressed or not (fixes Q1 and Q2).
//!
//! ```text
//! 0x00  "OVE2"
//! 0x04  u8 storage (0 stored as is, 1 zstd)    0x05  i8 zstd level (0 when stored as is)    0x06  u16 0
//! 0x08  u32 chunk size (0 when stored as is)    0x0C  u32 dictionary id (always 0)
//! 0x10  u64 unpacked length
//! 0x18  u32 chunk count                         0x1C  u32 0
//! 0x20  u32 compressed length of each chunk
//! then  the data: the chunks, or the bytes as they are
//! ```

use std::ops::Range;

/// The magic of an entry.
pub(crate) const ENTRY_MAGIC: &[u8; 4] = b"OVE2";

/// The fixed part of an entry header, bytes.
pub(crate) const ENTRY_HEADER: usize = 0x20;

/// The chunk size every kind uses.
pub(crate) const CHUNK: usize = 1 << 20;

/// The zstd level of what an install writes.
pub const LEVEL_INSTALL: i32 = 19;

/// The zstd level of what the game writes while it runs.
#[cfg(test)]
pub(crate) const LEVEL_PLAY: i32 = 3;

/// An entry is stored as is when zstd saves less than this share of its bytes (5%): numerator / 100.
pub(crate) const KEEP_IF_SMALLER_PCT: u64 = 95;

/// How an entry's data is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Storage {
    /// The bytes as they are.
    AsIs = 0,
    /// zstd chunks.
    Zstd = 1,
}

/// An entry's header as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryHeader {
    /// Stored as is or compressed.
    pub storage: Storage,
    /// The zstd level it was packed at (0 when stored as is).
    pub level: i8,
    /// The chunk size it was packed with (0 when stored as is).
    pub chunk: u32,
    /// The unpacked length (a `u64` on disk; one in memory fits a `usize`).
    pub unpacked: usize,
    /// Each chunk's range in the entry's bytes (empty when stored as is).
    pub chunks: Vec<Range<usize>>,
    /// Where the data starts in the entry's bytes.
    pub data: usize,
}
