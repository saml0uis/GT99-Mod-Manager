//! The kinds: what an entry's data is. One enum is the registry; nothing else lists kinds.
//!
//! * **On disk** a kind is its tag: four ASCII bytes read as a big-endian `u32` (`OVca` a
//!   car), stored little-endian (a hex dump shows `acVO`). A tag is stable for good; the enum's order is not part
//!   of the format.
//! * **Unknown tags** are not an error where entries are listed: the index keeps the raw tag and an older build
//!   skips entries it does not know ([`Kind::from_tag`] gives `None`).
//! * **Generic kinds:** a kind says what the data is, not where it is used. Media kinds (image, atlas, font,
//!   strings, layout, timeline, sound, music; `Event` is the career's race event) are added as their systems are built.
//! * **Versions** are per kind.
//!
//! Each item has one origin; GT2's game codes are the codes record; the player's choices and fields are the edits.
//! The catalog is one per content volume; the player's metadata is in `meta`.

/// Four ASCII bytes as a kind tag: the `u32` they spell big-endian (`OVtx` is `0x4F567478`). Files store it
/// little-endian like every integer, so a hex dump shows the bytes reversed (`xtVO`).
const fn tag(b: [u8; 4]) -> u32 {
    u32::from_be_bytes(b)
}

/// What an entry's data is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum Kind {
    /// A car: drawing data and typed specs (the merged model).
    Car = tag(*b"OVca"),
    /// A course head: what the course is and what its cells hold.
    Course = tag(*b"OVco"),
    /// A course cell. Sub = the cell's number.
    Cell = tag(*b"OVce"),
    /// A course's physics: road, walls, route sections, timing and AI lines.
    Physics = tag(*b"OVph"),
    /// A course's racing lines as the race drives them, made from its physics by the installer (GT1, GT3 and GT4
    /// courses).
    RaceLines = tag(*b"OVrl"),
    /// A texture set.
    TexSet = tag(*b"OVtx"),
    /// A source file exactly as its disc has it (never changed by mods). Sub = the file's number.
    Source = tag(*b"OVsr"),
    /// Where an item came from: the tools that made it, its input files, its parts for the identity
    /// across discs, the discs that hold it. A part's source entry `k` is `inputs[k]`.
    Origin = tag(*b"OVor"),
    /// The GT2 game codes of every car: one record in `GTL`, rows never removed.
    Codes = tag(*b"OVgc"),
    /// A content volume's catalog.
    Catalog = tag(*b"OVcg"),
    /// The player's edits on an item (`meta`): field values and part changes.
    Edits = tag(*b"OVed"),
    /// The player's field definitions (`meta`, one record).
    FieldDefs = tag(*b"OVfd"),
    /// The part kinds (`meta`, one record).
    PartKinds = tag(*b"OVpk"),
    /// The makers (`meta`, one record).
    Makers = tag(*b"OVmk"),
    /// A career event: a race, series, challenge, license test or Arcade race. Not a media event.
    Event = tag(*b"OVev"),
    /// One level of a license ladder.
    License = tag(*b"OVli"),
    /// A completion award.
    Award = tag(*b"OVaw"),
    /// A title's 2D art: images with their palettes, sprite fonts, named pieces and tach dials; a course's map
    /// under the course's ID.
    Ui2d = tag(*b"OVui"),
    /// A title's engine sound set (CARSOUND): its banks' recording tables and where their
    /// bytes are in the stored source files (no sample copied).
    EngineSound = tag(*b"OVes"),
    /// A title's used-car lots: the lots in rotation order, each a list of cars with
    /// a price and a paint.
    UsedLots = tag(*b"OVul"),
    /// GT2's classic race data (GT2 only): the program tables (`gt2-classic`), the car database's rows
    /// (`gt2-classic-cars`), the license demos (`gt2-classic-demos`) or one course's classic block under the course's
    /// ID.
    Gt2Classic = tag(*b"OVg2"),
    /// Facts set by hand about a title's cars and courses, applied by its installer: one record a file
    /// of `assets/insert/`, in the `game` volume (`records::insert`).
    Insert = tag(*b"OVin"),
    /// A league: its pages, its physics level and where the discs' events go, in the `game` volume
    /// (`records::league`).
    League = tag(*b"OVlg"),
    /// An event planned for a league, before it is put on what is installed, in the `game` volume
    /// (`records::league`).
    EventPlan = tag(*b"OVep"),
    /// The course groups and car tag words the planned events share: one record in the `game` volume
    /// (`records::league`).
    EventWords = tag(*b"OVew"),
}

/// How a kind's data is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    /// A typed record through the codec (and its raw blocks).
    Record,
    /// Bytes the container does not look into.
    Bytes,
}

/// Which volumes hold a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// The content volumes: `GT1` to `GT4` and `GTL`.
    Content,
    /// `meta`: the game's metadata, read-only to players.
    Meta,
}

impl Kind {
    /// Every kind, in tag order.
    pub const ALL: [Kind; 25] = [
        Kind::Award,
        Kind::Car,
        Kind::Cell,
        Kind::Catalog,
        Kind::Course,
        Kind::Edits,
        Kind::EventPlan,
        Kind::EngineSound,
        Kind::Event,
        Kind::EventWords,
        Kind::FieldDefs,
        Kind::Gt2Classic,
        Kind::Codes,
        Kind::Insert,
        Kind::League,
        Kind::License,
        Kind::Makers,
        Kind::Origin,
        Kind::Physics,
        Kind::PartKinds,
        Kind::RaceLines,
        Kind::Source,
        Kind::TexSet,
        Kind::Ui2d,
        Kind::UsedLots,
    ];

    /// The tag stored on disk.
    pub const fn tag(self) -> u32 {
        self as u32
    }

    /// The kind of a stored tag; `None` for a tag this build does not know (skip the entry, do not fail).
    pub fn from_tag(t: u32) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.tag() == t)
    }

    /// The version of this kind's records that this build writes and reads. Course 2: `Light.on`;
    /// version 1 courses still read (`Record::decode_version` for `Course`). Gt2Classic 2: the car
    /// rows and license demos; Gt2Classic 3: the event records and the car models' box facts; Gt2Classic 4: the
    /// opponent records,
    /// pick tables, Arcade part rows and car colors; Gt2Classic 5: Arcade's course lists; versions 1 to 4 still read.
    pub const fn version(self) -> u32 {
        match self {
            Kind::Course => 2,
            Kind::Car
            | Kind::Cell
            | Kind::Physics
            | Kind::RaceLines
            | Kind::TexSet
            | Kind::Source
            | Kind::Origin
            | Kind::Codes
            | Kind::Catalog
            | Kind::Edits
            | Kind::FieldDefs
            | Kind::PartKinds
            | Kind::Makers
            | Kind::Event
            | Kind::License
            | Kind::Award
            | Kind::Ui2d
            | Kind::EngineSound
            | Kind::UsedLots
            | Kind::Insert
            | Kind::League
            | Kind::EventPlan
            | Kind::EventWords => 1,
            Kind::Gt2Classic => 5,
        }
    }

    /// How its data is stored: source files as bytes; every other kind a typed record.
    pub const fn payload(self) -> Payload {
        match self {
            Kind::Source => Payload::Bytes,
            _ => Payload::Record,
        }
    }

    /// Which volumes hold it.
    pub const fn home(self) -> Home {
        match self {
            Kind::Edits | Kind::FieldDefs | Kind::PartKinds | Kind::Makers => Home::Meta,
            _ => Home::Content,
        }
    }

    /// Its name in docs and listings.
    pub const fn name(self) -> &'static str {
        match self {
            Kind::Car => "car",
            Kind::Course => "course",
            Kind::Cell => "cell",
            Kind::Physics => "physics",
            Kind::RaceLines => "race-lines",
            Kind::TexSet => "texset",
            Kind::Source => "source",
            Kind::Origin => "origin",
            Kind::Codes => "codes",
            Kind::Catalog => "catalog",
            Kind::Edits => "edits",
            Kind::FieldDefs => "field-defs",
            Kind::PartKinds => "part-kinds",
            Kind::Makers => "makers",
            Kind::Event => "event",
            Kind::License => "license",
            Kind::Award => "award",
            Kind::Ui2d => "ui2d",
            Kind::EngineSound => "engine-sound",
            Kind::UsedLots => "used-lots",
            Kind::Gt2Classic => "gt2-classic",
            Kind::Insert => "insert",
            Kind::League => "league",
            Kind::EventPlan => "event-plan",
            Kind::EventWords => "event-words",
        }
    }
}

#[cfg(test)]
mod tests;
