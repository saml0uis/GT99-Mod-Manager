//! The v2 index: used in place, without parsing it into per-entry values.
//!
//! ```text
//! 0x00  "OVOLIDX2"
//! 0x08  u32 format version (2)      0x0C  u32 strings
//! 0x10  u32 entries                 0x14  u32 files
//! 0x18  u64 index generation (+ 1 at every commit: what a running game checks)
//! 0x20  u64 strings offset          0x28  u64 rows offset
//! 0x30  u64 files offset            0x38  u64 XXH3 of everything after the header
//! strings  per string: u32 offset in the string bytes, u32 length; then the bytes. Sorted, unique: the content IDs
//! rows     8-aligned, fixed size ([`ROW`]), sorted by (ID number, kind, sub):
//!          u32 ID number, u32 kind, u32 sub, u32 file, u32 kind version, u32 0,
//!          u64 offset, u64 length, u64 unpacked length, u64 XXH3, [u8; 32] SHA-256
//! files    per file: u16 path length, path, u64 size, u64 generation, [u8; 32] SHA-256 of the file
//! ```
//!
//! An ID's number is its position in the string table: the small integer runtime code uses, valid for that
//! index only. Since the strings are sorted, rows in ID-number order are in key order.

/// The index file's name in its volume.
pub(crate) const INDEX_NAME: &str = "index.ovi";

/// The magic of an index.
pub(crate) const INDEX_MAGIC: &[u8; 8] = b"OVOLIDX2";

/// The header's size.
pub(crate) const INDEX_HEADER: usize = 0x40;

/// One entry row's size.
pub const ROW: usize = 88;

/// A content file the index names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRec {
    /// Its path in the volume (`/`-separated).
    pub path: String,
    /// Its size.
    pub size: u64,
    /// Its generation.
    pub generation: u64,
    /// SHA-256 of the whole file (the audit).
    pub sha256: [u8; 32],
}

/// One row as values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The ID's number (its position in the string table).
    pub id: u32,
    /// The kind's tag.
    pub kind: u32,
    /// The sub number.
    pub sub: u32,
    /// The file's number (its position in the file table).
    pub file: u32,
    /// The kind's record version.
    pub kind_version: u32,
    /// Where the entry starts in its file.
    pub offset: u64,
    /// The stored length.
    pub len: u64,
    /// The unpacked length.
    pub unpacked: u64,
    /// XXH3 of the stored bytes.
    pub xxh3: u64,
    /// SHA-256 of the unpacked bytes.
    pub sha_unpacked: [u8; 32],
}
