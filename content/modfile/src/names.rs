//! File names of a mod folder: every path stays inside the folder, and a file's size is checked before it is read.

use std::path::{Path, PathBuf};

use crate::Fault;

/// The most bytes one file of a mod may have (a 4096 x 4096 RGBA picture is 64 MB before PNG packs it).
pub(crate) const MAX_FILE: u64 = 256 << 20;
/// The most bytes a text file of a mod may have.
pub(crate) const MAX_TEXT: u64 = 4 << 20;
/// The most files a mod folder may hold.
pub(crate) const MAX_FILES: usize = 20_000;

/// Whether `p` is a path inside a mod folder: `/` between its parts, no part empty, `.` or `..`, no drive, no
/// backslash, no control character. The error says what is wrong, for a player.
pub(crate) fn name_ok(p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err("the name is empty".into());
    }
    if p.len() > 200 {
        return Err("the name is over 200 letters".into());
    }
    if p.starts_with('/') || p.contains('\\') || p.contains(':') {
        return Err("the name leads out of the mod's folder".into());
    }
    for part in p.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err("the name leads out of the mod's folder".into());
        }
        if part.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*')) {
            return Err("the name has a letter a file name cannot have".into());
        }
        if part.ends_with('.') || part.ends_with(' ') || part.starts_with(' ') {
            return Err("a part of the name starts or ends with a space or a dot".into());
        }
        if reserved(part) {
            return Err("the name is one Windows keeps for itself".into());
        }
    }
    Ok(())
}

/// Whether `part` (one folder or file name) is a name Windows keeps for a device, whatever its ending and letter
/// case: `con`, `prn`, `aux`, `nul`, `com1` to `com9`, `lpt1` to `lpt9`. No file of that name can be made there.
pub(crate) fn reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim().to_ascii_lowercase();
    let numbered = |word: &str| stem.strip_prefix(word).is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'));
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

/// `name` as one safe folder or file name: letters, digits, space, `-`, `_`, `.`, `'`, `(`, `)` kept, anything else
/// a space, runs of spaces one, at most 60 bytes; "mod" when nothing is left.
#[cfg(test)]
pub(crate) fn safe(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let keep = c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\'' | '(' | ')');
        let c = if keep { c } else { ' ' };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        if out.len() + c.len_utf8() > 60 {
            break;
        }
        out.push(c);
    }
    let out = out.trim_matches(|c| c == ' ' || c == '.').to_string();
    if out.is_empty() {
        "mod".to_string()
    } else if reserved(&out) {
        format!("mod {out}")
    } else {
        out
    }
}

/// The file `rel` of the folder `root`, refused when `rel` is not a path inside it ([`name_ok`]).
pub(crate) fn inside(root: &Path, rel: &str) -> Result<PathBuf, Fault> {
    name_ok(rel).map_err(|e| Fault::error(rel, format!("{e}. Rename the file.")))?;
    Ok(rel.split('/').fold(root.to_path_buf(), |p, part| p.join(part)))
}

/// The bytes of file `rel` of the folder `root`: a plain file (a link is refused: it could name a file outside the
/// folder) of at most `max` bytes, its size read before any of it is.
pub(crate) fn read(root: &Path, rel: &str, max: u64) -> Result<Vec<u8>, Fault> {
    let path = inside(root, rel)?;
    let mut at = root.to_path_buf();
    for part in rel.split('/') {
        at = at.join(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(Fault::error(rel, "this is a link to another place. Put the real file here."));
            }
            Ok(_) => {}
            Err(_) => return Err(Fault::error(rel, "the file is missing. Export again to get it back.")),
        }
    }
    let meta = std::fs::metadata(&path)
        .map_err(|_| Fault::error(rel, "the file is missing. Export again to get it back."))?;
    if !meta.is_file() {
        return Err(Fault::error(rel, "this is not a file. Export again to get it back."));
    }
    if meta.len() > max {
        return Err(Fault::error(
            rel,
            format!("the file is {} MB. The most is {} MB.", meta.len() >> 20, max >> 20),
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| Fault::error(rel, format!("the file cannot be read ({e}).")))?;
    // The size is checked again: the file may have grown between the two calls.
    if bytes.len() as u64 > max {
        return Err(Fault::error(rel, format!("the file is over {} MB.", max >> 20)));
    }
    Ok(bytes)
}

/// Text file `rel` of `root` (UTF-8, at most [`MAX_TEXT`]); a leading byte order mark is dropped.
pub(crate) fn read_text(root: &Path, rel: &str) -> Result<String, Fault> {
    let bytes = read(root, rel, MAX_TEXT)?;
    let s = String::from_utf8(bytes)
        .map_err(|_| Fault::error(rel, "the file is not plain text (UTF-8). Save it as plain text."))?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

/// Every file under `root`, as paths inside it with `/`, sorted. Links are refused, and more than [`MAX_FILES`]
/// files or folders deeper than 8.
pub(crate) fn list(root: &Path) -> Result<Vec<String>, Fault> {
    fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<String>) -> Result<(), Fault> {
        let shown = if rel.is_empty() { "the folder" } else { rel };
        if depth > 8 {
            return Err(Fault::error(shown, "folders inside folders, more than 8 deep. Move the files up."));
        }
        let rd = std::fs::read_dir(dir).map_err(|e| Fault::error(shown, format!("cannot be read ({e}).")))?;
        for e in rd {
            let e = e.map_err(|e| Fault::error(shown, format!("cannot be read ({e}).")))?;
            let Some(name) = e.file_name().to_str().map(str::to_string) else {
                return Err(Fault::error(shown, "a file name here is not text. Rename the file."));
            };
            let child = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            let ty = e
                .file_type()
                .map_err(|e| Fault::error(&child, format!("cannot be read ({e}).")))?;
            if ty.is_symlink() {
                return Err(Fault::error(&child, "this is a link to another place. Put the real file here."));
            }
            if ty.is_dir() {
                walk(&e.path(), &child, depth + 1, out)?;
            } else {
                out.push(child);
            }
            if out.len() > MAX_FILES {
                return Err(Fault::error("the folder", format!("more than {MAX_FILES} files.")));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, "", 0, &mut out)?;
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests;
