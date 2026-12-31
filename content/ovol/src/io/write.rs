//! Writing a v2 volume: one installer at a time holds the volume's lock and writes into it what
//! it is changing; a content file's generation goes up only when its bytes change; the index is written last,
//! from a scan, with its own generation one higher, which is what a running game watches to hot swap.

use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::lock::{InstallState, install_state, take};
use super::{bad, scan};
use crate::format::sha256;
use crate::format::lock::note_text;
use crate::format::{IndexBuf, file_bytes, index_bytes};
use crate::io::{TMP_SUFFIX, write_atomic};
use crate::models::container::file::Contents;
use crate::models::container::index::{INDEX_HEADER, INDEX_MAGIC, INDEX_NAME};
use crate::models::container::key::valid_path;
use crate::models::container::volume::{LOCK_NAME, LockNote, NOTE_NAME, VolumeName};

/// Who is writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    /// The game's installer or tools: any volume, level 19.
    Install,
    /// The game while it runs (a player's content): never `meta`, level 3.
    Player,
}

/// One installer at a time on a volume: it holds `install.lock` (an OS file lock, so it ends with the process
/// however the process ends) and notes what it changes in `install.note`, until [`Installer::commit`] or until
/// dropped.
///
/// A whole install ([`LockNote::whole`]) owns the volume: its commit removes every content file it did not write
/// in this run and every leftover `.tmp`, so the volume holds exactly what the install wrote.
#[derive(Debug)]
pub struct Installer {
    /// The volume's folder.
    pub dir: PathBuf,
    old: Option<IndexBuf>,
    whole: bool,
    /// The content files written in this run (paths as in the index).
    written: Mutex<BTreeSet<String>>,
    /// Whether this run has changed a file (then a drop before the commit leaves the volume install incomplete).
    changed: AtomicBool,
    held: Option<File>,
    done: bool,
}

impl Installer {
    /// Takes volume `name`'s lock under OVol folder `root` (an error when another installer holds it, or when a
    /// player writes `meta`) and notes what is changing. A lock left by a stopped installer is taken over.
    pub fn begin(root: &Path, name: VolumeName, who: Writer, note: &LockNote) -> io::Result<Installer> {
        if who == Writer::Player && !name.player_writable() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{}: read-only to players", name.dir()),
            ));
        }
        let dir = root.join(name.dir());
        std::fs::create_dir_all(&dir)?;
        let held = take(&dir.join(LOCK_NAME))?;
        let mut me = Installer {
            dir: dir.clone(),
            old: None,
            whole: note.whole,
            written: Mutex::new(BTreeSet::new()),
            changed: AtomicBool::new(false),
            held: Some(held),
            done: false,
        };
        write_atomic(&dir.join(NOTE_NAME), note_text(note).as_bytes())?;
        me.old = std::fs::read(dir.join(INDEX_NAME))
            .ok()
            .and_then(|b| IndexBuf::parse(b).ok());
        Ok(me)
    }

    /// Writes content file `rel` (`cars/<id>.ovf`; atomic) and returns its size. Its generation: 1 when new; the
    /// old one when the bytes at the old generation are the old file's; else the old one + 1.
    pub fn put(&self, rel: &str, contents: &Contents) -> io::Result<u64> {
        let p = self.dir.join(rel);
        if !valid_path(rel) {
            return Err(bad(&p, "file name (lowercase ASCII, D28)"));
        }
        let old = self.old.as_ref().and_then(|i| i.files().iter().find(|f| f.path == rel));
        let bytes = match old {
            None => file_bytes(contents, 1),
            Some(f) => file_bytes(contents, f.generation).and_then(|same| {
                if sha256(&same) == f.sha256 {
                    Ok(same)
                } else {
                    file_bytes(contents, f.generation + 1)
                }
            }),
        }
        .map_err(|e| bad(&p, e))?;
        self.changed.store(true, Ordering::SeqCst);
        write_atomic(&p, &bytes)?;
        self.written().insert(rel.to_string());
        Ok(bytes.len() as u64)
    }

    /// Removes content file `rel` (its entries leave the index at the commit); absent is fine.
    pub fn remove(&self, rel: &str) -> io::Result<()> {
        self.changed.store(true, Ordering::SeqCst);
        self.written().remove(rel);
        match std::fs::remove_file(self.dir.join(rel)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn written(&self) -> MutexGuard<'_, BTreeSet<String>> {
        // a panic in another thread's put cannot leave the set half changed: take it as is
        self.written.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// For a whole install, first removes the volume's content files this run did not write and every leftover
    /// `.tmp`; then scans the volume, writes `index.ovi` last (atomic) at the next index generation, and lets go of
    /// the lock.
    pub fn commit(mut self) -> io::Result<IndexBuf> {
        if self.whole {
            self.changed.store(true, Ordering::SeqCst);
            let keep = std::mem::take(&mut *self.written());
            prune(&self.dir, &self.dir, &keep)?;
        }
        let (files, entries) = scan(&self.dir)?;
        let generation = self.old.as_ref().map_or(1, |i| i.generation() + 1);
        let b = index_bytes(&files, &entries, generation).map_err(|e| bad(&self.dir, e))?;
        write_atomic(&self.dir.join(INDEX_NAME), &b)?;
        self.done = true;
        self.release(true);
        IndexBuf::parse(b).map_err(|e| bad(&self.dir, e))
    }

    /// Removes the lock and then the note while still holding the OS lock (when `clear`); then lets go of it.
    fn release(&mut self, clear: bool) {
        if clear {
            let _ = std::fs::remove_file(self.dir.join(LOCK_NAME));
            let _ = std::fs::remove_file(self.dir.join(NOTE_NAME));
        }
        self.held = None;
    }
}

impl Drop for Installer {
    /// Before the commit: a run that changed nothing clears the lock; one that changed files leaves it (not held),
    /// so readers see the volume as install incomplete until the next install.
    fn drop(&mut self) {
        if !self.done {
            let clear = !self.changed.load(Ordering::SeqCst);
            self.release(clear);
        }
    }
}

/// Removes under `d` every `.ovf` not in `keep` (paths relative to `root`, `/`-joined) and every `.tmp`.
/// Dot-named entries and the volume's own files (index, lock, note) are left alone.
fn prune(root: &Path, d: &Path, keep: &BTreeSet<String>) -> io::Result<()> {
    for e in std::fs::read_dir(d)? {
        let e = e?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if e.file_type()?.is_dir() {
            prune(root, &p, keep)?;
            continue;
        }
        let stray = if name.ends_with(TMP_SUFFIX) {
            true
        } else if name.ends_with(".ovf") {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            !keep.contains(&rel)
        } else {
            false
        };
        if stray {
            match std::fs::remove_file(&p) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
    }
    Ok(())
}

/// What an installer is changing in the volume at `dir` right now: Some only while an installer holds the lock
/// (None: no installer, or install incomplete; [`install_state`] tells those apart). The game reads this at
/// menus and shows those items as installing.
pub fn lock_note(dir: &Path) -> io::Result<Option<LockNote>> {
    Ok(match install_state(dir)? {
        InstallState::Installing(n) => Some(n),
        _ => None,
    })
}

/// The generation of the volume's index, read from its header only: a running game compares it at safe points
/// and reloads the volume when it went up.
pub fn index_generation(dir: &Path) -> io::Result<u64> {
    let p = dir.join(INDEX_NAME);
    let mut h = vec![0u8; INDEX_HEADER];
    let f = std::fs::File::open(&p)?;
    crate::io::read_at(&f, &mut h, 0)?;
    if &h[..8] != INDEX_MAGIC {
        return Err(bad(&p, "not an OVol v2 index"));
    }
    let mut g = [0u8; 8];
    g.copy_from_slice(&h[24..32]);
    Ok(u64::from_le_bytes(g))
}

#[cfg(test)]
mod tests;
