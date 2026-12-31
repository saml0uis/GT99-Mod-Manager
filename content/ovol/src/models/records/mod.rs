//! The records: each record's shape, with its bulk data in raw blocks.
//!
//! [`Record`] ties each top-level record type to its kind, and [`Record::decode_version`] is the one decode of an
//! entry that checks its kind version. `Volume::read_record` / `Ovol::read_record` (`io`), [`tree`] and
//! `ovol-tools dump` all decode through it.

pub mod car;
pub mod catalog;
pub mod codes;
pub mod course;
pub mod draw;
pub mod engine_sound;
pub mod event;
pub mod gt2_classic;
pub mod gt2_rows;
pub mod gt2_rows_text;
pub mod insert;
pub mod league;
pub mod material;
pub mod mesh;
pub mod meta;
pub mod model;
pub mod origin;
pub mod paths;
pub mod race_lines;
pub mod spec;
pub mod texture;
pub mod tuning;
pub mod ui2d;
pub mod used_lots;
pub mod value;

use std::fmt;
use std::io;

use crate::format::Error;
use crate::format::codec::{Codec, decode_blocks};
use crate::format::tree::{Node, Tree};
use crate::models::container::key::Key;
use crate::models::container::kind::Kind;

/// A top-level record type: what one entry of its kind decodes as. Every record kind (`Kind::payload` is
/// `Payload::Record`) has exactly one.
pub trait Record: Codec {
    /// Its kind.
    const KIND: Kind;

    /// The record from an entry's unpacked bytes stored at `kind_version` (a version with no reader is an
    /// error). This build reads only [`Kind::version`]. A later build that raises a kind's version and still reads
    /// older records overrides this for that type: a match on `kind_version`, the older layout decoded and
    /// migrated, every other version still [`RecordError::Version`].
    fn decode_version(kind_version: u32, u: &[u8]) -> Result<Self, RecordError> {
        check_version(Self::KIND, kind_version)?;
        decode_blocks(u, Self::KIND.name()).map_err(RecordError::Decode)
    }
}

/// The version check: `Ok` when `kind_version` is the one this build reads for `kind`.
pub(crate) fn check_version(kind: Kind, kind_version: u32) -> Result<(), RecordError> {
    if kind_version == kind.version() {
        Ok(())
    } else {
        Err(RecordError::Version {
            kind,
            stored: kind_version,
            reads: kind.version(),
        })
    }
}

macro_rules! record {
    ($($t:ty => $k:ident),* $(,)?) => {
        $(impl Record for $t {
            const KIND: Kind = Kind::$k;
        })*
    };
}

record! {
    car::Car => Car,
    course::Cell => Cell,
    course::Physics => Physics,
    race_lines::RaceLines => RaceLines,
    texture::TexSet => TexSet,
    origin::Origin => Origin,
    codes::Codes => Codes,
    catalog::Catalog => Catalog,
    meta::Edits => Edits,
    meta::FieldDefs => FieldDefs,
    meta::PartKinds => PartKinds,
    meta::Makers => Makers,
    insert::Insert => Insert,
    league::League => League,
    league::EventPlan => EventPlan,
    league::EventWords => EventWords,
    event::Event => Event,
    event::License => License,
    event::Award => Award,
    ui2d::Ui2d => Ui2d,
    engine_sound::EngineSound => EngineSound,
    used_lots::UsedLots => UsedLots,
}

/// Course version 2 added `Light.on` inside `Course.lighting`. Every version 1 course was written with `lighting`
/// None (no build before version 2 read a course's lighting), and an absent `Option` encodes the same in both
/// layouts, so a version 1 course decodes with the current types; one that holds lighting is refused.
impl Record for course::Course {
    const KIND: Kind = Kind::Course;

    fn decode_version(kind_version: u32, u: &[u8]) -> Result<Self, RecordError> {
        if kind_version != 1 {
            check_version(Self::KIND, kind_version)?;
            return decode_blocks(u, Self::KIND.name()).map_err(RecordError::Decode);
        }
        let c: course::Course = decode_blocks(u, Self::KIND.name()).map_err(RecordError::Decode)?;
        if c.lighting.is_some() {
            return Err(RecordError::Decode(Error(format!(
                "{}: course version 1 with lighting (no build wrote one)",
                c.id
            ))));
        }
        Ok(c)
    }
}

/// Gt2Classic version 2 added the car rows and the license demos, version 3 the event records and the car models' box
/// facts, version 4 the opponents, the pick tables, Arcade's part rows and the car colors, all as `#[codec(added)]`
/// parts, version 5 Arcade's course lists the same way: a version 1 to 4 record decodes with the current types, the
/// later parts None (an older install still drives free; a race asks for the newer install).
impl Record for gt2_classic::Gt2Classic {
    const KIND: Kind = Kind::Gt2Classic;

    fn decode_version(kind_version: u32, u: &[u8]) -> Result<Self, RecordError> {
        if !matches!(kind_version, 1..=4) {
            check_version(Self::KIND, kind_version)?;
        }
        decode_blocks(u, Self::KIND.name()).map_err(RecordError::Decode)
    }
}

/// Why a typed read failed. Every case is an error for that item, never a panic.
#[derive(Debug)]
pub enum RecordError {
    /// The entry is of another kind than the record type asked for (`key.kind`: the entry's tag).
    WrongKind {
        /// The entry's key.
        key: Key,
        /// The kind of the record type asked for.
        want: Kind,
    },
    /// The entry's kind version is one this build has no reader for.
    Version {
        /// The kind.
        kind: Kind,
        /// The version stored in the entry.
        stored: u32,
        /// The version this build reads.
        reads: u32,
    },
    /// The key is in more than one volume: the catalog (one per content volume under the same key), or any
    /// other key stored twice. Read it from each volume (`Ovol::read_each`).
    PerVolume {
        /// The key.
        key: Key,
    },
    /// Reading or unpacking the stored bytes failed (a missing file, the read check, damaged packing).
    Io(io::Error),
    /// The bytes do not decode as the record.
    Decode(Error),
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordError::WrongKind { key, want } => write!(
                f,
                "{} sub {}: kind {} is not {}",
                key.id,
                key.sub,
                Kind::from_tag(key.kind).map_or_else(|| format!("{:08x}", key.kind), |k| k.name().to_string()),
                want.name()
            ),
            RecordError::Version { kind, stored, reads } => {
                write!(f, "{} version {stored}: this build reads {reads}", kind.name())
            }
            RecordError::PerVolume { key } => {
                write!(f, "{} ({:08x}): in more than one volume", key.id, key.kind)
            }
            RecordError::Io(e) => write!(f, "{e}"),
            RecordError::Decode(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecordError {}

impl From<io::Error> for RecordError {
    fn from(e: io::Error) -> RecordError {
        RecordError::Io(e)
    }
}

fn node<T: Record + Tree>(kind_version: u32, u: &[u8]) -> Result<Node, RecordError> {
    T::decode_version(kind_version, u).map(|v| v.tree())
}

/// An entry's record (its unpacked bytes, stored at `kind_version`) as a generic tree, for viewers; `None` for a
/// kind stored as bytes (`Source`). Decodes through [`Record::decode_version`]: a version with no reader is an
/// error here too.
pub fn tree(kind: Kind, kind_version: u32, u: &[u8]) -> Option<Result<Node, RecordError>> {
    let v = kind_version;
    Some(match kind {
        Kind::Car => node::<car::Car>(v, u),
        Kind::Course => node::<course::Course>(v, u),
        Kind::Cell => node::<course::Cell>(v, u),
        Kind::Physics => node::<course::Physics>(v, u),
        Kind::RaceLines => node::<race_lines::RaceLines>(v, u),
        Kind::TexSet => node::<texture::TexSet>(v, u),
        Kind::Origin => node::<origin::Origin>(v, u),
        Kind::Codes => node::<codes::Codes>(v, u),
        Kind::Catalog => node::<catalog::Catalog>(v, u),
        Kind::Edits => node::<meta::Edits>(v, u),
        Kind::FieldDefs => node::<meta::FieldDefs>(v, u),
        Kind::PartKinds => node::<meta::PartKinds>(v, u),
        Kind::Makers => node::<meta::Makers>(v, u),
        Kind::Event => node::<event::Event>(v, u),
        Kind::License => node::<event::License>(v, u),
        Kind::Award => node::<event::Award>(v, u),
        Kind::Ui2d => node::<ui2d::Ui2d>(v, u),
        Kind::EngineSound => node::<engine_sound::EngineSound>(v, u),
        Kind::UsedLots => node::<used_lots::UsedLots>(v, u),
        Kind::Gt2Classic => node::<gt2_classic::Gt2Classic>(v, u),
        Kind::Insert => node::<insert::Insert>(v, u),
        Kind::League => node::<league::League>(v, u),
        Kind::EventPlan => node::<league::EventPlan>(v, u),
        Kind::EventWords => node::<league::EventWords>(v, u),
        Kind::Source => return None,
    })
}

#[cfg(test)]
mod tests;
