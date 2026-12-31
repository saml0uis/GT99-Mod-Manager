//! On-disk layouts. Pure functions over bytes: nothing here touches a file.
//!
//! * [`codec`]: the record codec (the derive's conventions, and the raw blocks);
//! * [`tree`]: a record as a generic tree, for viewers;
//! * [`file`](mod@file): a content file's header and TOC, read and written;
//! * [`index`]: the index, built and used in place, and fresh content IDs;
//! * [`lock`]: the install lock's note.

pub(crate) mod checks;
pub mod codec;
pub mod file;
pub mod index;
pub mod lock;
pub mod tree;

pub(crate) use file::{file_bytes, parse_file_header, parse_toc};
pub use index::IndexBuf;
pub(crate) use index::index_bytes;

use sha2::{Digest, Sha256};

/// A layout that does not read (or a value that cannot be written).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// SHA-256: the content identity.
pub fn sha256(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

/// XXH3-64: the read check of stored bytes.
pub fn xxh3(b: &[u8]) -> u64 {
    xxhash_rust::xxh3::xxh3_64(b)
}

/// A little-endian reader over a buffer; every read is checked.
pub(crate) struct Reader<'a> {
    b: &'a [u8],
    pub(crate) p: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(b: &'a [u8]) -> Self {
        Reader { b, p: 0 }
    }
    pub(crate) fn at(b: &'a [u8], p: usize) -> Self {
        Reader { b, p }
    }
    pub(crate) fn done(&self) -> bool {
        self.p == self.b.len()
    }
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let s = self
            .p
            .checked_add(n)
            .and_then(|e| self.b.get(self.p..e))
            .ok_or_else(|| Error("truncated".into()))?;
        self.p += n;
        Ok(s)
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }
    pub(crate) fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.arr()?))
    }
    pub(crate) fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.arr()?))
    }
    pub(crate) fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.arr()?))
    }
    pub(crate) fn hash(&mut self) -> Result<[u8; 32], Error> {
        self.arr()
    }
    pub(crate) fn name(&mut self) -> Result<String, Error> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| Error("a name not in UTF-8".into()))
    }
}

pub(crate) fn put_name(out: &mut Vec<u8>, s: &str, what: &str) -> Result<(), Error> {
    let n = u16::try_from(s.len()).map_err(|_| Error(format!("{what}: {} bytes, past 64 KiB", s.len())))?;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

pub(crate) fn u32_of(n: usize, what: &str) -> Result<u32, Error> {
    u32::try_from(n).map_err(|_| Error(format!("{what}: {n}, past u32")))
}
