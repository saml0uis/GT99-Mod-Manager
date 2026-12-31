//! A zip file, written and read by the game's own code: what a mod file (`.gtmod`) is.
//!
//! Written: every member stored, in the order given, with no time of day, so the same members give the same
//! bytes. Read: stored and deflate members by the central directory. A file from a stranger is refused whole when
//! a name leads out of it, a member is encrypted, a link or named twice, the sizes it states are over the limits
//! (checked before anything is unpacked), or a member is not what its size and CRC say.

use std::collections::BTreeMap;

use crate::names;

fn u16le(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at.checked_add(2)?).map(|s| usize::from(u16::from_le_bytes([s[0], s[1]])))
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// CRC-32 as zip has it.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// A zip of `files` (name, bytes), every member stored. An error when it is too large for a plain zip.
pub(crate) fn write(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let large = || "the mod file would be over 4 GB".to_string();
    let count = u16::try_from(files.len()).ok().filter(|n| *n < 0xFFFF).ok_or("too many files for one mod file")?;
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for (name, bytes) in files {
        let off = u32::try_from(out.len()).map_err(|_| large())?;
        let size = u32::try_from(bytes.len()).map_err(|_| large())?;
        let len = u16::try_from(name.len()).map_err(|_| format!("{name}: the name is too long"))?;
        let crc = crc32(bytes);
        let head = |sig: u32, central: bool| -> Vec<u8> {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            h.extend_from_slice(&20u16.to_le_bytes());
            // flags (bit 11: the name is UTF-8), stored, no time, 1980-01-01
            h.extend_from_slice(&0x0800u16.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&0x21u16.to_le_bytes());
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&size.to_le_bytes());
            h.extend_from_slice(&size.to_le_bytes());
            h.extend_from_slice(&len.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                // comment length, disk, internal attributes; external attributes; the member's place
                h.extend_from_slice(&[0; 6]);
                h.extend_from_slice(&0u32.to_le_bytes());
                h.extend_from_slice(&off.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4B50, false));
        out.extend_from_slice(bytes);
        cd.extend(head(0x0201_4B50, true));
    }
    let cd_off = u32::try_from(out.len()).map_err(|_| large())?;
    let cd_len = u32::try_from(cd.len()).map_err(|_| large())?;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}

/// One member as the central directory states it.
struct Entry {
    name: String,
    method: usize,
    crc: u32,
    packed: usize,
    size: u64,
    local: usize,
}

fn not() -> String {
    "not a mod file, or a damaged one. Get the file again.".to_string()
}

/// The end record in the file's last bytes `tail`: how many members, the directory's size and its place.
fn end(tail: &[u8]) -> Result<(usize, usize, usize), String> {
    // the last PK 5 6 in the final 64 KB and 22 bytes
    let lo = tail.len().saturating_sub(65_557);
    let at = (lo..tail.len().saturating_sub(21)).rev().find(|&i| tail.get(i..i + 4) == Some(&[0x50, 0x4B, 0x05, 0x06])).ok_or_else(not)?;
    let count = u16le(tail, at + 10).ok_or_else(not)?;
    let size = u32le(tail, at + 12).ok_or_else(not)? as usize;
    let off = u32le(tail, at + 16).ok_or_else(not)? as usize;
    if count == 0xFFFF || off == 0xFFFF_FFFF {
        return Err(not());
    }
    Ok((count, size, off))
}

/// The members the central directory `cd` states, each checked: its name, that it is a plain file, its size.
fn directory(cd: &[u8], count: usize, max_files: usize, max_total: u64) -> Result<Vec<Entry>, String> {
    if count > max_files {
        return Err(format!("{count} files in the mod file, at most {max_files} are read."));
    }
    let mut entries = Vec::new();
    let mut total = 0u64;
    let mut p = 0usize;
    for _ in 0..count {
        if cd.get(p..p + 4) != Some(&[0x50, 0x4B, 0x01, 0x02]) {
            return Err(not());
        }
        let field = |at: usize| u16le(cd, p + at).ok_or_else(not);
        let wide = |at: usize| u32le(cd, p + at).ok_or_else(not);
        let (made_by, flags, method) = (field(4)?, field(8)?, field(10)?);
        let (name_len, extra_len, note_len) = (field(28)?, field(30)?, field(32)?);
        let raw = cd.get(p + 46..p + 46 + name_len).ok_or_else(not)?;
        let name = std::str::from_utf8(raw).map_err(|_| "a file's name in the mod file is not plain text.".to_string())?.to_string();
        let e = Entry {
            name,
            method,
            crc: wide(16)?,
            packed: wide(20)? as usize,
            size: u64::from(wide(24)?),
            local: wide(42)? as usize,
        };
        let attributes = wide(38)?;
        p += 46 + name_len + extra_len + note_len;
        if e.name.ends_with('/') {
            continue;
        }
        let shown = crate::manifest::short(&e.name);
        names::name_ok(&e.name).map_err(|why| format!("{shown}: {why}."))?;
        if flags & 1 != 0 || flags & 0x40 != 0 || method == 99 {
            return Err(format!("{shown}: locked with a password. A mod file is not."));
        }
        // a Unix link: made by host 3, the mode's file type in the high 16 bits
        if made_by >> 8 == 3 && (attributes >> 16) & 0o170_000 == 0o120_000 {
            return Err(format!("{shown}: a link to another place. A mod file holds its files themselves."));
        }
        if method != 0 && method != 8 {
            return Err(format!("{shown}: packed in a way this game does not read. Get the file again."));
        }
        total = total.saturating_add(e.size);
        if e.size > names::MAX_FILE {
            return Err(format!("{shown}: over {} MB. Get the file again.", names::MAX_FILE >> 20));
        }
        if total > max_total {
            return Err(format!("the mod file unpacks to over {} MB.", max_total >> 20));
        }
        entries.push(e);
    }
    Ok(entries)
}

fn damaged(e: &Entry) -> String {
    format!("{}: damaged. Get the file again.", crate::manifest::short(&e.name))
}

/// Where a member's bytes start, from its local header `head` (30 bytes at `e.local`).
fn data_at(e: &Entry, head: &[u8]) -> Result<usize, String> {
    if head.get(..4) != Some(&[0x50, 0x4B, 0x03, 0x04]) {
        return Err(damaged(e));
    }
    Ok(e.local + 30 + u16le(head, 26).ok_or_else(|| damaged(e))? + u16le(head, 28).ok_or_else(|| damaged(e))?)
}

/// A member's bytes from its packed ones, checked against the size and CRC the directory states.
fn unpack(e: &Entry, packed: &[u8]) -> Result<Vec<u8>, String> {
    let bytes = match e.method {
        0 => packed.to_vec(),
        _ => miniz_oxide::inflate::decompress_to_vec_with_limit(packed, e.size as usize).map_err(|_| damaged(e))?,
    };
    if bytes.len() as u64 != e.size || crc32(&bytes) != e.crc {
        return Err(damaged(e));
    }
    Ok(bytes)
}

/// The members of zip `b` by name. `max_files` and `max_total` (bytes unpacked, all members together) are checked
/// on what the directory states before any member is unpacked, and each member again as it is. The error is a
/// line for a player.
pub(crate) fn read(b: &[u8], max_files: usize, max_total: u64) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let (count, cd_size, cd_off) = end(b)?;
    let cd = cd_off.checked_add(cd_size).and_then(|e| b.get(cd_off..e)).ok_or_else(not)?;
    let mut out = BTreeMap::new();
    for e in directory(cd, count, max_files, max_total)? {
        let data = data_at(&e, b.get(e.local..).unwrap_or_default())?;
        let packed = data.checked_add(e.packed).and_then(|end| b.get(data..end)).ok_or_else(|| damaged(&e))?;
        let bytes = unpack(&e, packed)?;
        if out.insert(e.name.clone(), bytes).is_some() {
            return Err(format!("{}: twice in the mod file.", crate::manifest::short(&e.name)));
        }
    }
    Ok(out)
}

/// The most bytes of a zip's directory that are read to find one member.
const MAX_DIRECTORY: usize = 16 << 20;

/// The one member `name` of the zip `file` of `len` bytes, of at most `max` bytes: only the directory and that
/// member are read (a mod's `mod.txt`, to show the mod's name without unpacking it). None when it has no such
/// member.
pub(crate) fn member(file: &mut (impl std::io::Read + std::io::Seek), len: u64, name: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
    use std::io::SeekFrom;
    let mut part = |at: u64, n: usize| -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; n];
        file.seek(SeekFrom::Start(at)).and_then(|_| file.read_exact(&mut buf)).map_err(|_| not())?;
        Ok(buf)
    };
    let tail = len.min(65_557) as usize;
    let (count, cd_size, cd_off) = end(&part(len - tail as u64, tail)?)?;
    if cd_size > MAX_DIRECTORY || (cd_off as u64).saturating_add(cd_size as u64) > len {
        return Err(not());
    }
    let entries = directory(&part(cd_off as u64, cd_size)?, count, names::MAX_FILES, u64::MAX)?;
    let Some(e) = entries.iter().find(|e| e.name == name) else { return Ok(None) };
    if e.size > max || e.packed as u64 > max.max(1024) || (e.local as u64).saturating_add(30) > len {
        return Err(damaged(e));
    }
    let data = data_at(e, &part(e.local as u64, 30)?)?;
    if (data as u64).saturating_add(e.packed as u64) > len {
        return Err(damaged(e));
    }
    unpack(e, &part(data as u64, e.packed)?).map(Some)
}

#[cfg(test)]
mod tests;
