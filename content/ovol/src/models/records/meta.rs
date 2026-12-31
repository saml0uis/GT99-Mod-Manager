//! The `meta` volume's records: the player's edits and tags per item, the field definitions, the part
//! kinds and the makers. Developer metadata: read-only to players, shipped with releases.

use crate::format::codec::Codec;

use super::model::Names;
use super::tuning::PartOption;
use super::value::{FieldDef, Value};

/// The part kinds' record.
pub const PART_KINDS_ID: &str = "part-kinds";
/// The makers' record.
pub const MAKERS_ID: &str = "makers";
/// The file of the field definitions, part kinds and makers.
pub const DEFS_FILE: &str = "defs.ovf";

/// One field's value on an item, with an optional note saying why.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct FieldValue {
    /// The field (a definition's name).
    pub field: String,
    /// The value (None: cleared on purpose, the source's default not used).
    pub value: Option<Value>,
    /// Why (free text).
    pub note: Option<String>,
}

/// A change to a car's part options.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum PartEdit {
    /// Add an option.
    Add(PartOption),
    /// Remove the option of this kind and stage.
    Remove {
        /// The part kind.
        kind: String,
        /// The stage.
        stage: u8,
    },
}

/// The player's edits on one item (keyed by its content ID): field values and part changes. Applied when the item is
/// built (values that override a record's field, marked user) or read beside it (tags).
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Edits {
    /// Field values, sorted by field.
    pub values: Vec<FieldValue>,
    /// Part changes, in order.
    pub parts: Vec<PartEdit>,
}

/// The player's own field definitions (the built-in ones are in code).
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct FieldDefs {
    /// The definitions, sorted by scope and name.
    pub defs: Vec<FieldDef>,
}

/// One part kind's definition.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct PartKind {
    /// The permanent id (`turbo`, `nos`, `custom_axle_fitting`).
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// The shop that sells it (None: not sold in a shop).
    pub shop: Option<String>,
    /// The exclusive group: one fitted part per group (None: its own kind).
    pub group: Option<String>,
    /// The order the fitted parts' operations apply in (lower first).
    pub order: u16,
    /// Its adjustable settings.
    pub params: Vec<FieldDef>,
}

/// Every part kind.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct PartKinds {
    /// The kinds, sorted by id.
    pub kinds: Vec<PartKind>,
}

/// What a maker row is.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MakerKind {
    /// A car maker.
    Maker = 0,
    /// A tuner.
    Tuner = 1,
    /// A brand of another maker.
    Brand = 2,
}

/// One maker.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Maker {
    /// The permanent id (`nissan`): cars, dealership pages, mods and saves point at it.
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// Maker, tuner or brand.
    pub kind: MakerKind,
    /// The owning maker (`nismo` -> `nissan`).
    pub parent: Option<String>,
    /// The country, ISO 3166 alpha-2 lowercase (`jp`): the dealership grouping key.
    pub country: Option<String>,
    /// GT1's code letter.
    pub gt1: Option<String>,
    /// GT2's maker byte.
    pub gt2: Option<u8>,
    /// GT3's maker string.
    pub gt3: Option<String>,
    /// GT4's maker id.
    pub gt4: Option<u8>,
}

/// Every maker.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Makers {
    /// The makers, sorted by id.
    pub makers: Vec<Maker>,
}
