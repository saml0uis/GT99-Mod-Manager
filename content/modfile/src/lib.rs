//! A player's mod folder: the files Export writes, the player edits and Check reads.
//!
//! A mod is a base item plus the player's changes. Export writes a folder from the installed records; Check makes
//! the same export again in memory, compares the player's folder with it and gets an
//! [`edit::Edit`]: only what the player changed. [`edit::apply_car`] puts an Edit on the base records. A folder nobody
//! touched gives an empty Edit, so its records are the base's, byte for byte.
//!
//! * `names`: file names that stay inside the folder, files read with their size checked first.
//! * `text`: the plain line files (`name = value  # unit, limits`) and how a number is printed and read.
//! * `manifest`: `mod.txt`.
//! * `glb`: glTF 2.0 binary: the model types, with the writer, the reader and the accessor reads in files of
//!   their own under it.
//! * `specs`: `specs.txt`, a car's name, price and specs (a GT2 car: its own rows).
//! * `texture`, `paints`: the PNG pictures and `paints.txt`.
//! * `pack`, `zip`: the mod file (`.gtmod`), which holds only what the player changed. Under `pack`: the
//!   changed-lines file, the pictures, a car's and a track's members, and the search that proves a mod file
//!   holds none of the game's data.
//! * `model`: a car as `car.glb`, a road as `road.glb` (the probe's writer; geometry is not read back yet).
//!
//! `names` and `zip` are private to the crate. The other modules are public for the game, the installer and the
//! examples, each with only the items those use.
//!
//! Files come from strangers: no path leads out of its folder, sizes are checked before memory is taken, and every
//! fault is a [`Fault`] with a line a player can act on. Nothing here panics on a file's content.

#![forbid(unsafe_code)]

pub mod edit;
pub mod folder;
pub mod glb;
pub mod manifest;
pub mod model;
mod names;
pub mod pack;
pub mod paints;
pub mod specs;
pub mod text;
pub mod texture;
pub mod track;
mod zip;

/// How bad a fault is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The mod cannot be installed until it is fixed.
    Error,
    /// The mod installs; the player should know.
    Warning,
}

/// One line of `check.txt`: the file, and what is wrong with what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Error or warning.
    pub level: Level,
    /// The file, as a path inside the mod folder (`cars/gt2-nr34n/specs.txt`).
    pub file: String,
    /// What is wrong and what to do, in whole sentences.
    pub text: String,
}

impl Fault {
    /// An error in `file`.
    pub(crate) fn error(file: &str, text: impl Into<String>) -> Fault {
        Fault {
            level: Level::Error,
            file: file.to_string(),
            text: text.into(),
        }
    }

    /// A warning about `file`.
    pub(crate) fn warning(file: &str, text: impl Into<String>) -> Fault {
        Fault {
            level: Level::Warning,
            file: file.to_string(),
            text: text.into(),
        }
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.text)
    }
}

impl std::error::Error for Fault {}

/// Every fault found, in the order found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Faults(pub Vec<Fault>);

impl Faults {
    /// Adds an error.
    pub fn error(&mut self, file: &str, text: impl Into<String>) {
        self.0.push(Fault::error(file, text));
    }

    /// Adds a warning.
    pub fn warning(&mut self, file: &str, text: impl Into<String>) {
        self.0.push(Fault::warning(file, text));
    }

    /// Whether any is an error.
    pub fn stops(&self) -> bool {
        self.0.iter().any(|f| f.level == Level::Error)
    }

    /// How many are errors.
    pub fn errors(&self) -> usize {
        self.0.iter().filter(|f| f.level == Level::Error).count()
    }

    /// `check.txt`: a line for each fault, or "No problems.".
    pub fn check_txt(&self) -> String {
        if self.0.is_empty() {
            return "No problems.\n".to_string();
        }
        let mut s = String::new();
        for f in &self.0 {
            if f.level == Level::Warning {
                s.push_str("Note. ");
            }
            s.push_str(&f.to_string());
            s.push('\n');
        }
        s
    }
}

/// SHA-256 of `bytes` as 64 hex digits.
pub(crate) fn sha_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let d = sha2::Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}
