//! A v2 content file's header and TOC ([`crate::models::container::file`]).

use std::collections::BTreeMap;

use super::{Error, Reader, put_name, u32_of};
use crate::format::xxh3;
use crate::models::container::entry::Entry;
use crate::models::container::file::{ALIGN, Contents, FILE_HEADER, FILE_MAGIC, FORMAT_VERSION, FileHeader};
use crate::models::container::key::{Key, valid_id};

/// The header of a file `size` bytes long, from its first [`FILE_HEADER`] bytes.
pub(crate) fn parse_file_header(h: &[u8], size: u64) -> Result<FileHeader, Error> {
    if h.len() < FILE_HEADER || &h[..8] != FILE_MAGIC {
        return Err(Error("not an OVol v2 content file".into()));
    }
    let mut r = Reader::at(h, 8);
    let version = r.u32()?;
    if version != FORMAT_VERSION {
        return Err(Error(format!("content file version {version}")));
    }
    let header = FileHeader {
        entries: r.u32()?,
        toc_offset: r.u64()?,
        toc_len: r.u64()?,
        generation: r.u64()?,
        toc_xxh3: r.u64()?,
    };
    if h[0x30..FILE_HEADER].iter().any(|&b| b != 0) {
        return Err(Error("content file: reserved header bytes not zero".into()));
    }
    if header.toc_offset < FILE_HEADER as u64 || header.toc_offset.checked_add(header.toc_len) != Some(size) {
        return Err(Error("content file: the TOC is not at the end".into()));
    }
    Ok(header)
}

fn put_entry(out: &mut Vec<u8>, e: &Entry) -> Result<(), Error> {
    put_name(out, &e.key.id, "a content ID")?;
    out.extend_from_slice(&e.key.kind.to_le_bytes());
    out.extend_from_slice(&e.key.sub.to_le_bytes());
    out.extend_from_slice(&e.kind_version.to_le_bytes());
    out.extend_from_slice(&e.offset.to_le_bytes());
    out.extend_from_slice(&e.len.to_le_bytes());
    out.extend_from_slice(&e.unpacked.to_le_bytes());
    out.extend_from_slice(&e.xxh3.to_le_bytes());
    out.extend_from_slice(&e.sha_unpacked);
    Ok(())
}

/// The TOC: XXH3 checked; every entry aligned, inside the file and before the TOC; keys valid and in order.
pub(crate) fn parse_toc(toc: &[u8], header: &FileHeader) -> Result<Vec<Entry>, Error> {
    if xxh3(toc) != header.toc_xxh3 {
        return Err(Error("content file: TOC check failed".into()));
    }
    let mut r = Reader::new(toc);
    let mut out: Vec<Entry> = Vec::with_capacity((header.entries as usize).min(1 << 20));
    for _ in 0..header.entries {
        let id = r.name()?;
        let e = Entry {
            key: Key {
                id,
                kind: r.u32()?,
                sub: r.u32()?,
            },
            kind_version: r.u32()?,
            offset: r.u64()?,
            len: r.u64()?,
            unpacked: r.u64()?,
            xxh3: r.u64()?,
            sha_unpacked: r.hash()?,
        };
        if !valid_id(&e.key.id) {
            return Err(Error(format!("content file: content ID {:?}", e.key.id)));
        }
        if e.offset < FILE_HEADER as u64
            || !e.offset.is_multiple_of(ALIGN as u64)
            || e.offset.checked_add(e.len).is_none_or(|end| end > header.toc_offset)
        {
            return Err(Error(format!("content file: {:?} outside the data", e.key)));
        }
        if out.last().is_some_and(|p| p.key >= e.key) {
            return Err(Error(format!("content file: {:?} out of order", e.key)));
        }
        out.push(e);
    }
    if !r.done() {
        return Err(Error("content file: bytes after the TOC's entries".into()));
    }
    Ok(out)
}

/// Where stored bytes already went in a file being written: (offset, bytes), for one (XXH3, length).
type Copies<'a> = Vec<(u64, &'a [u8])>;

/// A content file's bytes at `generation`: entries in key order, each 64-byte aligned; entries with the same
/// stored bytes share one copy. Content IDs must be valid.
pub(crate) fn file_bytes(contents: &Contents, generation: u64) -> Result<Vec<u8>, Error> {
    let mut out = vec![0u8; FILE_HEADER];
    let mut toc = Vec::new();
    let mut seen: BTreeMap<(u64, usize), Copies<'_>> = BTreeMap::new();
    for (key, s) in contents {
        if !valid_id(&key.id) {
            return Err(Error(format!("content ID {:?}", key.id)));
        }
        let h = xxh3(&s.bytes);
        let same = seen.entry((h, s.bytes.len())).or_default();
        let offset = match same.iter().find(|(_, b)| *b == s.bytes.as_slice()) {
            Some(&(o, _)) => o,
            None => {
                out.resize(out.len().next_multiple_of(ALIGN), 0);
                let o = out.len() as u64;
                out.extend_from_slice(&s.bytes);
                same.push((o, &s.bytes));
                o
            }
        };
        let e = Entry {
            key: key.clone(),
            kind_version: s.kind_version,
            offset,
            len: s.bytes.len() as u64,
            unpacked: s.unpacked,
            xxh3: h,
            sha_unpacked: s.sha_unpacked,
        };
        put_entry(&mut toc, &e)?;
    }
    out.resize(out.len().next_multiple_of(ALIGN), 0);
    let toc_off = out.len() as u64;
    out.extend_from_slice(&toc);
    out[0..8].copy_from_slice(FILE_MAGIC);
    out[8..12].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    out[12..16].copy_from_slice(&u32_of(contents.len(), "entries")?.to_le_bytes());
    out[16..24].copy_from_slice(&toc_off.to_le_bytes());
    out[24..32].copy_from_slice(&(toc.len() as u64).to_le_bytes());
    out[32..40].copy_from_slice(&generation.to_le_bytes());
    out[40..48].copy_from_slice(&xxh3(&toc).to_le_bytes());
    Ok(out)
}
