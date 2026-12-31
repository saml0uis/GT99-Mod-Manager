//! The insert facts (kind `Insert`, tag `OVin`, version 1): facts about a title's cars and courses that the disc
//! does not give. The title's installer applies them as the last step of each item and marks each value in the
//! item's `Origin` (`crate::insert`). They are written in `assets/insert/` and built into the `game` volume by
//! `content/assets`.
//!
//! There is one record per file, under a fixed ID ([`id`]): `gt2-insert`, `gt3-insert` and `gt4-insert` for the
//! titles, `editions-insert` for the cars editions add. A title's installer reads its record whole and reports
//! facts for items its disc does not have. The editions' own makers are a `Makers` record (`editions-makers`).
//!
//! The record (fields in this order):
//!
//! | field | type | what |
//! |---|---|---|
//! | `file` | text | the file the facts were written in, as the marks name it (`assets/insert/gt4.yaml`) |
//! | `facts` | list of [`Fact`] | in the order they apply: file order (by line) |
//! | `spellings` | list of [`Spelling`] | how the title's own names spell a maker, in file order |
//!
//! A [`Fact`] is the item's content ID, what it sets ([`Set`]: its variant as a byte, then the value) and the line
//! of the file it is written on (from 1).

use crate::format::codec::Codec;

use super::catalog::CourseLayout;

/// The ID of title `title`'s record (`gt4` gives `gt4-insert`).
pub fn id(title: &str) -> String {
    format!("{title}-insert")
}

/// The ID of the editions' record.
pub(crate) const EDITIONS_ID: &str = "editions-insert";
/// The ID of the editions' own makers (a `Makers` record).
pub(crate) const EDITIONS_MAKERS_ID: &str = "editions-makers";

/// What a fact sets.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub enum Set {
    /// A car's maker: a maker id (`Description::maker`).
    Maker(String),
    /// The content ID of the car whose description, spec and rows this car shows.
    DataFrom(String),
    /// A free-text note, kept in the item's `Origin` only (`not in game`: a car file the game does not offer).
    Note(String),
    /// A course's layout (`CourseLine::layout`).
    Layout(CourseLayout),
}

/// One fact about an item.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    /// The item's content ID.
    pub id: String,
    /// What it sets.
    pub set: Set,
    /// The line of the file it is written on (from 1).
    pub line: u32,
}

/// How a title's own names spell a maker: a name whose first words are `words` (lowercase) is maker `maker`'s.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct Spelling {
    /// The words, lowercase (`alfa romeo`).
    pub words: String,
    /// The maker id.
    pub maker: String,
}

/// One file of insert facts.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Insert {
    /// The file they were written in, as the marks name it.
    pub file: String,
    /// The facts, in the order they apply.
    pub facts: Vec<Fact>,
    /// The maker spellings, in file order.
    pub spellings: Vec<Spelling>,
}
