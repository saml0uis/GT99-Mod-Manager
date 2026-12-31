//! Packing one entry.

use super::Error;
use crate::compression::zstd_err;
use crate::format::sha256;
use crate::models::container::entry::Stored;
use crate::models::container::header::{CHUNK, ENTRY_MAGIC, KEEP_IF_SMALLER_PCT, Storage};

fn u32_of(n: usize, what: &str) -> Result<u32, Error> {
    u32::try_from(n).map_err(|_| Error(format!("entry: {what} {n} past u32")))
}

/// An entry header followed by `data`: `lens` are the chunks' compressed lengths (empty when stored as is).
pub(crate) fn assemble(
    storage: Storage,
    level: i32,
    unpacked: usize,
    lens: &[usize],
    data: &[&[u8]],
) -> Result<Vec<u8>, Error> {
    let level = i8::try_from(level).map_err(|_| Error(format!("entry: level {level}")))?;
    let chunk = if storage == Storage::Zstd { CHUNK } else { 0 };
    let total = 0x20 + lens.len() * 4 + data.iter().map(|d| d.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(ENTRY_MAGIC);
    out.push(storage as u8);
    out.extend_from_slice(&level.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&u32_of(chunk, "chunk")?.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(unpacked as u64).to_le_bytes());
    out.extend_from_slice(&u32_of(lens.len(), "chunks")?.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for &l in lens {
        out.extend_from_slice(&u32_of(l, "chunk length")?.to_le_bytes());
    }
    data.iter().for_each(|d| out.extend_from_slice(d));
    Ok(out)
}

/// `data` stored as it is.
pub fn as_is(data: &[u8]) -> Result<Vec<u8>, Error> {
    assemble(Storage::AsIs, 0, data.len(), &[], &[data])
}

/// `data` packed with zstd at `level` in [`CHUNK`]-byte chunks.
pub fn pack(data: &[u8], level: i32) -> Result<Vec<u8>, Error> {
    let mut c = zstd::bulk::Compressor::new(level).map_err(zstd_err)?;
    let chunks = data
        .chunks(CHUNK)
        .map(|ch| c.compress(ch).map_err(zstd_err))
        .collect::<Result<Vec<_>, _>>()?;
    let lens: Vec<usize> = chunks.iter().map(Vec::len).collect();
    let parts: Vec<&[u8]> = chunks.iter().map(Vec::as_slice).collect();
    assemble(Storage::Zstd, level, data.len(), &lens, &parts)
}

/// The smaller of packed and as is, by the 5% rule: packed only when it is under 95% of the bytes as they
/// are. Empty data is stored as is.
pub(crate) fn choose(data: &[u8], packed: Vec<u8>) -> Result<Vec<u8>, Error> {
    let plain = 0x20 + data.len() as u64;
    if !data.is_empty() && (packed.len() as u64) * 100 < plain * KEEP_IF_SMALLER_PCT {
        Ok(packed)
    } else {
        as_is(data)
    }
}

/// `data` as an entry by the 5% rule at `level`.
pub fn store(data: &[u8], level: i32) -> Result<Vec<u8>, Error> {
    if data.is_empty() {
        return as_is(data);
    }
    choose(data, pack(data, level)?)
}

/// `data` as an entry to write at `kind_version`, by the 5% rule at `level`.
pub fn stored(data: &[u8], kind_version: u32, level: i32) -> Result<Stored, Error> {
    Ok(Stored {
        kind_version,
        bytes: store(data, level)?,
        unpacked: data.len() as u64,
        sha_unpacked: sha256(data),
    })
}
