//! The sector lines a disc stores for a course (GT3's markers, GT4's checkpoint sets).

use crate::format::codec::Codec;

use super::super::paths::Paths;

/// What a disc's sector set marks.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SectorKind {
    /// The timing gates the split times come from (GT3 markers type 2 key 0, GT4 checkpoint set 0); `timing` is
    /// built from them.
    Splits = 0,
    /// The data logger's sector lines (GT3 markers type 2 key 1, GT4 checkpoint set 1).
    Logger = 1,
    /// A start line copy the game never reads (GT3 markers type 0).
    Start = 2,
    /// A finish line copy the game never reads (GT3 markers type 1).
    Finish = 3,
    /// Stored, no reader found: the set's `tag` says which.
    #[default]
    Unknown = 4,
}

/// A sector line at a distance along the route.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct SectorLine {
    /// The line's distance along the route, meters.
    pub dist_m: f64,
    /// The stored word (GT3, GT4: the f32 meters' bits).
    pub raw: u32,
}

/// One list of sector lines as the title stores it.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct SectorSet {
    /// What the lines mark.
    pub kind: SectorKind,
    /// The set's tag as the title stores it: GT3 the marker type and key (0xFFFF: none); GT4 the checkpoint set's
    /// number, then 0.
    pub tag: [u16; 2],
    /// The runway section the set belongs to (GT4's `Rnw4SubCourse` number, which an event picks; None: the
    /// course's own).
    pub section: Option<u16>,
    /// The lines in the stored order.
    pub lines: Vec<SectorLine>,
}
