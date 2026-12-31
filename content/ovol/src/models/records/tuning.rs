//! Tuning parts as flexible data. A part option changes the car's spec through operations on its tunable
//! paths; the game applies the fitted parts at run time as decorators (`RecordSpec` -> `Filled` -> `Tuned`). Part
//! kinds are definitions in `meta` ([`super::meta::PartKinds`]), not a Rust enum.

use crate::format::codec::Codec;

use super::value::Value;

/// How an operation changes a spec value.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum How {
    /// Replace it.
    Set = 0,
    /// Multiply it.
    Scale = 1,
    /// Add to it.
    Add = 2,
}

/// One change to the car's spec: a tunable path (`engine.torque_curve`, `body.inertia.yaw_kgm2`), how, and the
/// operand.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Op {
    /// The tunable path (checked against the spec's published paths at install).
    pub path: String,
    /// How it changes.
    pub how: How,
    /// The operand.
    pub value: Value,
}

/// Whether a shop offers a part.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Offered {
    /// Sold in its shop.
    Sold = 0,
    /// Not offered (kept for export and for edits that unlock it).
    Locked = 1,
    /// Available without buying (rally cars' dirt tires in Spec II).
    Unlocked = 2,
}

/// One part a car can fit.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct PartOption {
    /// The part kind (a `PartKinds` id: `turbo`, `nos`, ...).
    pub kind: String,
    /// The shop stage (0 = stock).
    pub stage: u8,
    /// Credits (None: not sold).
    pub price: Option<u32>,
    /// Whether it is offered.
    pub offered: Offered,
    /// What it does to the spec.
    pub effect: Vec<Op>,
    /// Its own settings and data, typed by the kind's parameter definitions.
    pub params: Vec<(String, Value)>,
}

/// Which option of a kind is stock.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum PartRef {
    /// The n-th option of this kind among the car's own.
    Own(u32),
    /// The n-th option of this kind of another owner (a title's generic car, another car).
    Of {
        /// The owner's content ID.
        owner: String,
        /// Its position among that owner's options of this kind.
        index: u32,
    },
    /// A row of the title's shared table for this kind (wheels).
    Table(u32),
}

/// The stock part of one kind.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct StockPart {
    /// The part kind.
    pub kind: String,
    /// Which option is stock.
    pub part: PartRef,
}

/// A car's tuning: its own part options and its stock parts.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Tuning {
    /// The car's own part options.
    pub parts: Vec<PartOption>,
    /// The stock part of each kind.
    pub stock: Vec<StockPart>,
}
