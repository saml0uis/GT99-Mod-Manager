//! Reading an entry: its header, the whole unpacked bytes, or a range of them.

use std::ops::Range;

use super::Error;
use crate::compression::zstd_err;
use crate::models::container::header::{ENTRY_HEADER, ENTRY_MAGIC, EntryHeader, Storage};

fn u32_at(b: &[u8], o: usize) -> Result<u32, Error> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| Error("entry: truncated header".into()))
}

/// The header of an entry from its first bytes `b` (at least the header and the chunk table). `total`: the
/// entry's stored length, checked against the header (the data must end exactly there).
fn parse(b: &[u8], total: usize) -> Result<EntryHeader, Error> {
    if b.get(..4) != Some(ENTRY_MAGIC) {
        return Err(Error("entry: not an OVE2 entry".into()));
    }
    let storage = match b.get(4) {
        Some(0) => Storage::AsIs,
        Some(1) => Storage::Zstd,
        x => return Err(Error(format!("entry: storage {x:?}"))),
    };
    let level = b[5] as i8;
    let chunk = u32_at(b, 8)?;
    let unpacked = u64::from_le_bytes(
        b.get(0x10..0x18)
            .ok_or_else(|| Error("entry: truncated header".into()))?
            .try_into()
            .map_err(|_| Error("entry: header".into()))?,
    );
    let n = u32_at(b, 0x18)? as usize;
    if b[6..8] != [0, 0] || u32_at(b, 0x0C)? != 0 || u32_at(b, 0x1C)? != 0 {
        return Err(Error("entry: reserved header fields not zero".into()));
    }
    let unpacked = usize::try_from(unpacked).map_err(|_| Error("entry: unpacked length past memory".into()))?;
    match storage {
        Storage::AsIs => {
            if chunk != 0 || n != 0 || level != 0 {
                return Err(Error("entry: stored as is with chunk fields".into()));
            }
            if total.checked_sub(ENTRY_HEADER) != Some(unpacked) {
                return Err(Error(format!("entry: {unpacked} bytes stored as is in {total}")));
            }
            Ok(EntryHeader {
                storage,
                level,
                chunk,
                unpacked,
                chunks: Vec::new(),
                data: ENTRY_HEADER,
            })
        }
        Storage::Zstd => {
            if chunk == 0 || n != unpacked.div_ceil(chunk as usize) {
                return Err(Error(format!("entry: {n} chunks of {chunk} for {unpacked} bytes")));
            }
            let data = ENTRY_HEADER
                .checked_add(n.checked_mul(4).ok_or_else(|| Error("entry: chunk table".into()))?)
                .ok_or_else(|| Error("entry: chunk table".into()))?;
            let mut p = data;
            let mut chunks = Vec::with_capacity(n.min(1 << 16));
            for i in 0..n {
                let l = u32_at(b, ENTRY_HEADER + i * 4)? as usize;
                let end = p
                    .checked_add(l)
                    .ok_or_else(|| Error("entry: chunk past the end".into()))?;
                chunks.push(p..end);
                p = end;
            }
            if p != total {
                return Err(Error(format!("entry: chunks end at {p}, the entry at {total}")));
            }
            Ok(EntryHeader {
                storage,
                level,
                chunk,
                unpacked,
                chunks,
                data,
            })
        }
    }
}

/// The header of a whole entry `b`.
pub fn header(b: &[u8]) -> Result<EntryHeader, Error> {
    parse(b, b.len())
}

/// The unpacked bytes of entry `b`.
pub fn unpack(b: &[u8]) -> Result<Vec<u8>, Error> {
    let h = header(b)?;
    if h.storage == Storage::AsIs {
        return Ok(b[h.data..].to_vec());
    }
    let mut d = zstd::bulk::Decompressor::new().map_err(zstd_err)?;
    let mut out = vec![0u8; h.unpacked];
    let chunk = h.chunk as usize;
    for (k, r) in h.chunks.iter().enumerate() {
        let o = k * chunk;
        let want = (h.unpacked - o).min(chunk);
        let n = d
            .decompress_to_buffer(&b[r.clone()], &mut out[o..o + want])
            .map_err(zstd_err)?;
        if n != want {
            return Err(Error("entry: a chunk of the wrong length".into()));
        }
    }
    Ok(out)
}

/// Unpacked bytes `want` of an entry `total` bytes long, reading only what they need: `read(offset, len)` returns
/// the entry's stored bytes there (the header and chunk table, then only the chunks the range touches).
pub(crate) fn unpack_range(
    read: &mut dyn FnMut(u64, usize) -> std::io::Result<Vec<u8>>,
    total: usize,
    want: Range<usize>,
) -> Result<Vec<u8>, Error> {
    let io = |e: std::io::Error| Error(format!("entry: read: {e}"));
    let head = read(0, ENTRY_HEADER.min(total)).map_err(io)?;
    let n = u32_at(&head, 0x18)? as usize;
    let table = ENTRY_HEADER + n.checked_mul(4).ok_or_else(|| Error("entry: chunk table".into()))?;
    if table > total {
        return Err(Error("entry: chunk table past the end".into()));
    }
    let mut first = head;
    first.extend(read(ENTRY_HEADER as u64, table - ENTRY_HEADER).map_err(io)?);
    let h = parse(&first, total)?;
    let (from, to) = (
        want.start.min(h.unpacked),
        want.end.min(h.unpacked).max(want.start.min(h.unpacked)),
    );
    if from == to {
        return Ok(Vec::new());
    }
    if h.storage == Storage::AsIs {
        return read((h.data + from) as u64, to - from).map_err(io);
    }
    let chunk = h.chunk as usize;
    let (a, z) = (from / chunk, (to - 1) / chunk);
    let mut d = zstd::bulk::Decompressor::new().map_err(zstd_err)?;
    let mut out = Vec::with_capacity(to - from);
    for k in a..=z {
        let r = &h.chunks[k];
        let packed = read(r.start as u64, r.len()).map_err(io)?;
        let len = (h.unpacked - k * chunk).min(chunk);
        let piece = d.decompress(&packed, len).map_err(zstd_err)?;
        if piece.len() != len {
            return Err(Error("entry: a chunk of the wrong length".into()));
        }
        let lo = from.saturating_sub(k * chunk);
        let hi = (to - k * chunk).min(len);
        out.extend_from_slice(&piece[lo..hi]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
