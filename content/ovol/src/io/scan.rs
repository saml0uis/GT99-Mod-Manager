//! A volume's index rebuilt from its content files' own TOCs, in memory: what a reader falls back to and what an
//! installer's commit writes.

use std::io;
use std::path::Path;

use super::bad;
use super::read::ContentFile;
use crate::format::sha256;
use crate::io::TMP_SUFFIX;
use crate::models::container::entry::Entry;
use crate::models::container::index::FileRec;
use crate::models::container::key::valid_path;

/// A volume's files and its entries (each with its file's number), in key order: what an index is built from.
pub type Scanned = (Vec<FileRec>, Vec<(Entry, u32)>);

/// Every content file under `dir` (`.ovf`, not dot-named, not a write in progress) and every entry with its file's
/// number, in key order. A key in two files is an error.
pub fn scan(dir: &Path) -> io::Result<Scanned> {
    let mut paths = Vec::new();
    collect(dir, dir, &mut paths)?;
    paths.sort();
    let mut files = Vec::with_capacity(paths.len());
    let mut all: Vec<(Entry, u32)> = Vec::new();
    for (k, rel) in paths.iter().enumerate() {
        if !valid_path(rel) {
            return Err(bad(dir, format!("file name {rel:?} (lowercase ASCII, D28)")));
        }
        let p = dir.join(rel);
        let f = ContentFile::open(&p)?;
        let bytes = std::fs::read(&p)?;
        files.push(FileRec {
            path: rel.clone(),
            size: f.info.size,
            generation: f.info.header.generation,
            sha256: sha256(&bytes),
        });
        all.extend(f.info.entries.into_iter().map(|e| (e, k as u32)));
    }
    all.sort_by(|a, b| a.0.key.cmp(&b.0.key));
    if let Some(w) = all.windows(2).find(|w| w[0].0.key == w[1].0.key) {
        return Err(bad(
            dir,
            format!(
                "{:?} in both {} and {}",
                w[0].0.key, files[w[0].1 as usize].path, files[w[1].1 as usize].path
            ),
        ));
    }
    Ok((files, all))
}

fn collect(root: &Path, d: &Path, out: &mut Vec<String>) -> io::Result<()> {
    let rd = match std::fs::read_dir(d) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for e in rd {
        let e = e?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with(TMP_SUFFIX) {
            continue;
        }
        if e.file_type()?.is_dir() {
            collect(root, &p, out)?;
        } else if name.ends_with(".ovf") {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push(rel);
        }
    }
    Ok(())
}
