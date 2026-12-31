//! Files and the OS: the only module that touches files. An OVol on disk.
//!
//! * the OS primitives: positional reads ([`read_at`]) and atomic writes ([`write_atomic`]);
//! * [`read`]: content files, volumes (index used in place, the XXH3 check on every read), the whole OVol across
//!   its volumes. Nothing on the read side writes.
//! * [`scan`](mod@scan): a volume's index rebuilt from its content files' own TOCs (in memory).
//! * [`write`](mod@write): the installer (lock note, generations, index last); the signals a running game checks
//!   to hot swap.
//! * [`game`]: the game's own files (its menu layout and pictures), shipped as a volume of their own.
//! * [`lock`]: the install lock's state (no installer, installing, install incomplete).

use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

pub mod game;
pub mod lock;
pub mod read;
pub mod scan;
pub mod write;

pub use lock::{InstallIncomplete, InstallState, install_state};
pub use read::{ContentFile, Ovol, Volume};
pub use scan::scan;
pub use write::{Installer, Writer, index_generation, lock_note};

fn bad(path: &Path, what: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{}: {what}", path.display()))
}

/// Read counters, per thread and always counted (the game logs them per load phase when `GTL_LOAD_TIMES` is set).
pub mod stats {
    use std::cell::Cell;
    thread_local! {
        /// This thread's (positional reads, their bytes, whole-file reads (indexes), their bytes, files opened): per
        /// thread, so a phase timed on one thread does not count a worker's reads (and a worker's phase counts its own).
        static N: Cell<[u64; 5]> = const { Cell::new([0; 5]) };
    }
    fn add(i: usize, v: u64) {
        N.with(|n| {
            let mut a = n.get();
            a[i] += v;
            n.set(a);
        });
    }
    /// This thread's (reads, bytes, whole-file reads, their bytes, opens) now.
    pub fn now() -> [u64; 5] {
        N.with(Cell::get)
    }
    pub(crate) fn read(n: usize) {
        add(0, 1);
        add(1, n as u64);
    }
    pub(crate) fn whole(n: usize) {
        add(2, 1);
        add(3, n as u64);
    }
    pub(crate) fn open() {
        add(4, 1);
    }
}

/// The suffix of an atomic write in progress.
pub const TMP_SUFFIX: &str = ".tmp";

/// Fills `buf` from `f` at `off` (one positional read; no seek position is shared).
#[cfg(unix)]
pub fn read_at(f: &File, buf: &mut [u8], off: u64) -> io::Result<()> {
    stats::read(buf.len());
    std::os::unix::fs::FileExt::read_exact_at(f, buf, off)
}

/// Fills `buf` from `f` at `off` (positional reads until full).
#[cfg(windows)]
pub fn read_at(f: &File, mut buf: &mut [u8], mut off: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    stats::read(buf.len());
    while !buf.is_empty() {
        let n = f.seek_read(buf, off)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short read"));
        }
        buf = &mut buf[n..];
        off += n as u64;
    }
    Ok(())
}

/// Writes `bytes` to `path` atomically: to `path` + `.tmp`, synced, then renamed over `path` (its folder made
/// first). A reader sees the old file or the new one, never half; one that has the old file open keeps reading it.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(TMP_SUFFIX);
    let tmp = PathBuf::from(tmp);
    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}
