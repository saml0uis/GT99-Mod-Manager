//! v2 volumes: one per source of content, each a folder with its own index and install lock.
//!
//! ```text
//! <ovol>/gt1/ gt2/ gt3/ gt4/   one volume per installed title
//! <ovol>/gtl/                  GT Legacy: content not from a disc (player-made and modded tracks and cars,
//!                              fusion events, custom menus)
//! <ovol>/meta/                 development metadata (fields, field definitions, choices), read-only to players
//! ```
//!
//! The game's own files are one more volume, `content/game`, in no OVol root ([`VolumeName::Game`]).
//!
//! No layers: a key exists once. Mods edit, add or delete in their title's volume (GTL when they belong to none).

use super::kind::Home;

/// The install lock: held with an OS file lock while an installer writes the volume; present but not held
/// after an installer stopped before its commit (install incomplete).
pub(crate) const LOCK_NAME: &str = "install.lock";

/// The install note beside the lock: what the installer is changing ([`LockNote`]).
pub(crate) const NOTE_NAME: &str = "install.note";

/// The first line of a lock note.
pub(crate) const LOCK_NOTE_HEAD: &str = "ovol-lock 2";

/// A volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VolumeName {
    /// Gran Turismo.
    Gt1,
    /// Gran Turismo 2.
    Gt2,
    /// Gran Turismo 3.
    Gt3,
    /// Gran Turismo 4.
    Gt4,
    /// GT Legacy: content not from a disc.
    Gtl,
    /// The game's metadata.
    Meta,
    /// The game's own files (its menu layout and pictures), shipped with it: no title and not in [`VolumeName::ALL`], so
    /// no OVol root opens it. The game does by itself (`io::game`).
    Game,
}

impl VolumeName {
    /// Every volume of an OVol root, in lookup order.
    pub const ALL: [VolumeName; 6] = [
        VolumeName::Gt1,
        VolumeName::Gt2,
        VolumeName::Gt3,
        VolumeName::Gt4,
        VolumeName::Gtl,
        VolumeName::Meta,
    ];

    /// Its folder under the OVol folder.
    pub const fn dir(self) -> &'static str {
        match self {
            VolumeName::Gt1 => "gt1",
            VolumeName::Gt2 => "gt2",
            VolumeName::Gt3 => "gt3",
            VolumeName::Gt4 => "gt4",
            VolumeName::Gtl => "gtl",
            VolumeName::Meta => "meta",
            VolumeName::Game => "game",
        }
    }

    /// The kinds it holds.
    pub const fn home(self) -> Home {
        match self {
            VolumeName::Meta => Home::Meta,
            _ => Home::Content,
        }
    }

    /// Whether players' installs may write it (`meta` and `game` are the game's own: read-only to players).
    pub(crate) const fn player_writable(self) -> bool {
        !matches!(self, VolumeName::Meta | VolumeName::Game)
    }
}

/// What an installer is changing, written to `install.note` while it holds the lock: the game shows these items as
/// installing, not selectable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LockNote {
    /// The whole volume (a title being installed or restored).
    pub whole: bool,
    /// The content IDs being changed (when not the whole volume).
    pub ids: Vec<String>,
}
