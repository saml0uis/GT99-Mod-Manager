//! The v2 index ([`crate::models::container::index`]): built from a volume's entries, and used in place.

use std::collections::BTreeSet;

use super::{Error, Reader, put_name, u32_of};
use crate::format::xxh3;
use crate::models::container::entry::Entry;
use crate::models::container::file::FORMAT_VERSION;
use crate::models::container::index::{FileRec, INDEX_HEADER, INDEX_MAGIC, ROW, Row};
use crate::models::container::key::{Key, valid_id, valid_path};

/// The index's bytes at `generation`: `entries` (each with its file's number) must be in key order with no key
/// twice; IDs and paths valid.
pub(crate) fn index_bytes(files: &[FileRec], entries: &[(Entry, u32)], generation: u64) -> Result<Vec<u8>, Error> {
    if let Some(w) = entries.windows(2).find(|w| w[0].0.key >= w[1].0.key) {
        return Err(Error(format!("index: {:?} out of order or twice", w[1].0.key)));
    }
    let ids: Vec<&str> = entries
        .iter()
        .map(|(e, _)| e.key.id.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if let Some(bad) = ids.iter().find(|i| !valid_id(i)) {
        return Err(Error(format!("index: content ID {bad:?}")));
    }
    let mut body = Vec::new();
    // strings
    let strings_off = INDEX_HEADER as u64;
    let mut at = 0u32;
    for id in &ids {
        body.extend_from_slice(&at.to_le_bytes());
        body.extend_from_slice(&u32_of(id.len(), "a content ID")?.to_le_bytes());
        at = at
            .checked_add(id.len() as u32)
            .ok_or_else(|| Error("index: strings past u32".into()))?;
    }
    ids.iter().for_each(|id| body.extend_from_slice(id.as_bytes()));
    body.resize(body.len().next_multiple_of(8), 0);
    // rows
    let rows_off = (INDEX_HEADER + body.len()) as u64;
    let mut n = 0usize;
    for (e, f) in entries {
        while ids[n] != e.key.id {
            n += 1;
        }
        if *f as usize >= files.len() {
            return Err(Error(format!("index: {:?} in file {f} of {}", e.key, files.len())));
        }
        for v in [n as u32, e.key.kind, e.key.sub, *f, e.kind_version, 0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        for v in [e.offset, e.len, e.unpacked, e.xxh3] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&e.sha_unpacked);
    }
    // files
    let files_off = (INDEX_HEADER + body.len()) as u64;
    for f in files {
        if !valid_path(&f.path) {
            return Err(Error(format!("index: path {:?}", f.path)));
        }
        put_name(&mut body, &f.path, "a file path")?;
        body.extend_from_slice(&f.size.to_le_bytes());
        body.extend_from_slice(&f.generation.to_le_bytes());
        body.extend_from_slice(&f.sha256);
    }
    let mut out = Vec::with_capacity(INDEX_HEADER + body.len());
    out.extend_from_slice(INDEX_MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&u32_of(ids.len(), "strings")?.to_le_bytes());
    out.extend_from_slice(&u32_of(entries.len(), "entries")?.to_le_bytes());
    out.extend_from_slice(&u32_of(files.len(), "files")?.to_le_bytes());
    for v in [generation, strings_off, rows_off, files_off, xxh3(&body)] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&body);
    Ok(out)
}

/// An index in memory, used in place: checked once when made, then looked up by binary search with no per-entry
/// values made.
#[derive(Clone, Debug)]
pub struct IndexBuf {
    buf: Vec<u8>,
    strings: usize,
    entries: usize,
    strings_off: usize,
    rows_off: usize,
    generation: u64,
    files: Vec<FileRec>,
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn le64(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

impl IndexBuf {
    /// Checks `buf` (header, XXH3 of the body, sections in bounds, strings valid, sorted and unique, rows in key
    /// order with their files present) and keeps it.
    pub fn parse(buf: Vec<u8>) -> Result<IndexBuf, Error> {
        if buf.len() < INDEX_HEADER || &buf[..8] != INDEX_MAGIC {
            return Err(Error("not an OVol v2 index".into()));
        }
        if le32(&buf, 8) != FORMAT_VERSION {
            return Err(Error(format!("index version {}", le32(&buf, 8))));
        }
        let (strings, entries, nfiles) = (
            le32(&buf, 12) as usize,
            le32(&buf, 16) as usize,
            le32(&buf, 20) as usize,
        );
        let generation = le64(&buf, 24);
        let at = |o: usize| usize::try_from(le64(&buf, o)).map_err(|_| Error("index: offset past memory".into()));
        let (strings_off, rows_off, files_off) = (at(32)?, at(40)?, at(48)?);
        if xxh3(&buf[INDEX_HEADER..]) != le64(&buf, 56) {
            return Err(Error("index: check failed".into()));
        }
        let table_end = strings.checked_mul(8).and_then(|n| n.checked_add(strings_off));
        let rows_end = entries.checked_mul(ROW).and_then(|n| n.checked_add(rows_off));
        if strings_off != INDEX_HEADER
            || table_end.is_none_or(|e| e > rows_off)
            || !rows_off.is_multiple_of(8)
            || rows_end != Some(files_off)
            || files_off > buf.len()
        {
            return Err(Error("index: sections out of place".into()));
        }
        let mut files = Vec::with_capacity(nfiles.min(1 << 20));
        let mut r = Reader::at(&buf, files_off);
        for _ in 0..nfiles {
            let f = FileRec {
                path: r.name()?,
                size: r.u64()?,
                generation: r.u64()?,
                sha256: r.hash()?,
            };
            if !valid_path(&f.path) {
                return Err(Error(format!("index: path {:?}", f.path)));
            }
            files.push(f);
        }
        if !r.done() {
            return Err(Error("index: bytes after the file table".into()));
        }
        let idx = IndexBuf {
            buf,
            strings,
            entries,
            strings_off,
            rows_off,
            generation,
            files,
        };
        let bytes_start = idx.strings_off + idx.strings * 8;
        let mut prev: Option<&str> = None;
        for i in 0..idx.strings {
            let (o, n) = (
                le32(&idx.buf, idx.strings_off + i * 8) as usize,
                le32(&idx.buf, idx.strings_off + i * 8 + 4) as usize,
            );
            let s = bytes_start
                .checked_add(o)
                .and_then(|a| Some(a..a.checked_add(n)?))
                .filter(|r| r.end <= idx.rows_off)
                .and_then(|r| std::str::from_utf8(&idx.buf[r]).ok())
                .ok_or_else(|| Error(format!("index: string {i} out of place")))?;
            if !valid_id(s) || prev.is_some_and(|p| p >= s) {
                return Err(Error(format!("index: content ID {s:?} invalid or out of order")));
            }
            prev = Some(s);
        }
        let mut last: Option<(u32, u32, u32)> = None;
        for i in 0..idx.entries {
            let r = idx.row(i);
            if r.id as usize >= idx.strings
                || r.file as usize >= idx.files.len()
                || last.is_some_and(|l| l >= (r.id, r.kind, r.sub))
            {
                return Err(Error(format!("index: row {i} out of order or pointing nowhere")));
            }
            last = Some((r.id, r.kind, r.sub));
        }
        Ok(idx)
    }

    /// The index's generation: + 1 at every commit.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The content files.
    pub fn files(&self) -> &[FileRec] {
        &self.files
    }

    /// Entries.
    pub fn len(&self) -> usize {
        self.entries
    }

    /// No entries.
    pub fn is_empty(&self) -> bool {
        self.entries == 0
    }

    /// Distinct content IDs.
    pub fn ids(&self) -> usize {
        self.strings
    }

    /// Content ID number `n` (checked when made, so `n < ids()` is all it needs).
    pub fn id(&self, n: u32) -> &str {
        let at = self.strings_off + n as usize * 8;
        let (o, l) = (le32(&self.buf, at) as usize, le32(&self.buf, at + 4) as usize);
        let start = self.strings_off + self.strings * 8 + o;
        std::str::from_utf8(&self.buf[start..start + l]).unwrap_or("")
    }

    /// The number of content ID `id`.
    pub(crate) fn id_number(&self, id: &str) -> Option<u32> {
        let (mut lo, mut hi) = (0usize, self.strings);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.id(mid as u32).cmp(id) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(mid as u32),
            }
        }
        None
    }

    /// Row `i` (`i < len()`).
    pub fn row(&self, i: usize) -> Row {
        let o = self.rows_off + i * ROW;
        let b = &self.buf;
        let mut sha = [0u8; 32];
        sha.copy_from_slice(&b[o + 56..o + 88]);
        Row {
            id: le32(b, o),
            kind: le32(b, o + 4),
            sub: le32(b, o + 8),
            file: le32(b, o + 12),
            kind_version: le32(b, o + 16),
            offset: le64(b, o + 24),
            len: le64(b, o + 32),
            unpacked: le64(b, o + 40),
            xxh3: le64(b, o + 48),
            sha_unpacked: sha,
        }
    }

    fn lower(&self, k: (u32, u32, u32)) -> usize {
        let (mut lo, mut hi) = (0usize, self.entries);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let r = self.row(mid);
            if (r.id, r.kind, r.sub) < k {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        lo
    }

    /// The row of `key`.
    pub fn find(&self, key: &Key) -> Option<Row> {
        let id = self.id_number(&key.id)?;
        let i = self.lower((id, key.kind, key.sub));
        (i < self.entries)
            .then(|| self.row(i))
            .filter(|r| (r.id, r.kind, r.sub) == (id, key.kind, key.sub))
    }

    /// The rows of content ID `id`, in key order.
    pub fn rows_of(&self, id: &str) -> Vec<Row> {
        let Some(n) = self.id_number(id) else { return Vec::new() };
        (self.lower((n, 0, 0))..self.lower((n + 1, 0, 0)))
            .map(|i| self.row(i))
            .collect()
    }

    /// A row as an [`Entry`] (with its key's ID as a string).
    pub fn entry(&self, r: &Row) -> Entry {
        Entry {
            key: Key {
                id: self.id(r.id).to_string(),
                kind: r.kind,
                sub: r.sub,
            },
            kind_version: r.kind_version,
            offset: r.offset,
            len: r.len,
            unpacked: r.unpacked,
            xxh3: r.xxh3,
            sha_unpacked: r.sha_unpacked,
        }
    }

    /// A content ID not in this index: `<prefix>-<n>` with the smallest unused `n` from 1. `prefix` must be a
    /// valid ID that names the volume (for example `gtl-car`), so the ID is unique across volumes too.
    #[cfg(test)]
    pub(crate) fn fresh_id(&self, prefix: &str) -> Result<String, Error> {
        if !valid_id(prefix) {
            return Err(Error(format!("ID prefix {prefix:?}")));
        }
        (1..=u64::from(u32::MAX))
            .map(|n| format!("{prefix}-{n}"))
            .find(|id| self.id_number(id).is_none())
            .filter(|id| valid_id(id))
            .ok_or_else(|| Error(format!("no free ID for {prefix:?}")))
    }
}

#[cfg(test)]
mod tests;
