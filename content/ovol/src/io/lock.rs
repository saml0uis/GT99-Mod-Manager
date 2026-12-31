//! A volume's install lock: `install.lock`, held with an OS file lock by the one installer that writes the
//! volume, and `install.note`, what that installer is changing.
//!
//! * Held (an installer runs): readers keep the old index; the game shows the noted items as installing.
//! * Present but not held: an installer stopped before its commit (killed, or failed after it changed files).
//!   The volume is **install incomplete**: [`Volume::open`](super::Volume::open) refuses it with
//!   [`InstallIncomplete`]; the next installer takes the lock over and writes the volume again.
//! * Absent: no installer.
//!
//! The note is its own file because an OS file lock on Windows also blocks other processes from reading the
//! locked file.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::bad;
use crate::format::lock::parse_note;
use crate::models::container::volume::{LOCK_NAME, LockNote, NOTE_NAME};

/// What the install lock of a volume says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallState {
    /// No installer.
    Idle,
    /// An installer holds the lock and is changing these items (a missing note reads as the whole volume).
    Installing(LockNote),
    /// An installer stopped before its commit: install again. Its note when it wrote one.
    Incomplete(Option<LockNote>),
}

/// The error [`Volume::open`](super::Volume::open) gives for an install-incomplete volume (inside an
/// [`io::Error`] of kind `Other`; find it with [`InstallIncomplete::of`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallIncomplete {
    /// The volume's folder.
    pub dir: PathBuf,
    /// What the stopped installer was changing, when it noted it.
    pub note: Option<LockNote>,
}

impl std::fmt::Display for InstallIncomplete {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: install incomplete (an installer stopped before it finished); install again",
            self.dir.display()
        )
    }
}

impl std::error::Error for InstallIncomplete {}

impl InstallIncomplete {
    /// The install-incomplete error inside `e`, if that is what it is.
    pub fn of(e: &io::Error) -> Option<&InstallIncomplete> {
        e.get_ref()?.downcast_ref()
    }

    /// As an [`io::Error`].
    pub fn into_io(self) -> io::Error {
        io::Error::other(self)
    }
}

/// The install state of the volume at `dir`. Takes a shared OS lock on `install.lock` for a moment, never waits.
pub fn install_state(dir: &Path) -> io::Result<InstallState> {
    let lock = dir.join(LOCK_NAME);
    let f = match File::open(&lock) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(InstallState::Idle),
        Err(e) => return Err(e),
    };
    let held = match f.try_lock_shared() {
        Ok(()) => false,
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(e)) => return Err(e),
    };
    drop(f);
    if !held && !lock.exists() {
        // an installer finished and removed the lock between the game's open and the game's try
        return Ok(InstallState::Idle);
    }
    let note = read_note(dir)?;
    Ok(if held {
        InstallState::Installing(note.unwrap_or(LockNote {
            whole: true,
            ids: Vec::new(),
        }))
    } else {
        InstallState::Incomplete(note)
    })
}

fn read_note(dir: &Path) -> io::Result<Option<LockNote>> {
    match std::fs::read_to_string(dir.join(NOTE_NAME)) {
        Ok(t) => parse_note(&t).map(Some).map_err(|e| bad(dir, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// How often and how long [`take`] tries when the lock is held (a reader's shared lock lasts a moment).
const TRIES: u32 = 10;
const WAIT: Duration = Duration::from_millis(20);

/// Takes `install.lock` at `lock` for an installer: creates it, or takes over one no process holds (a stopped
/// installer's). The OS lock lasts as long as the returned file is open, and ends with the process however it ends.
pub(super) fn take(lock: &Path) -> io::Result<File> {
    for _ in 0..TRIES {
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        match f.try_lock() {
            // a lock on a file a finishing installer has just removed locks nothing: open again
            Ok(()) if lock.exists() => return Ok(f),
            Ok(()) => continue,
            Err(TryLockError::WouldBlock) => std::thread::sleep(WAIT),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::WouldBlock,
        format!("{}: another installer is running", lock.display()),
    ))
}
