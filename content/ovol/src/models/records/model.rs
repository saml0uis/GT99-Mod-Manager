//! v2 shared item types: where an item came from, its names, levels of detail, placed meshes, and game files kept
//! as bytes.

use crate::format::codec::Codec;

/// Where an item came from: the game, the disc, the original code, the source files with their SHA-256, and the
/// adapter that made the records. Every item has one.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// The game: `"GT2"`, `"GT3"`, `"ours"`, ...
    pub game: String,
    /// The disc's identity (a known hash or serial); empty for the game's own content.
    pub disc: String,
    /// The original code or name (GT2 car `t2t1n`, course stem `sprint2`, GT3 model `pg0002`).
    pub code: String,
    /// The source files: (file name as the game names it, SHA-256 hex of its bytes).
    pub files: Vec<(String, String)>,
    /// The adapter and its version (`gt2-ovol 1`).
    pub adapter: String,
}

/// A row of a title's own database this record was read from (D35a): a reference into a stored source file, with
/// the hash of the row's bytes so the title's code can check it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct RowRef {
    /// The source file, as the item's origin names its input (`specdb`, `paramdb_eu.db`, `CARINF.DAT`).
    pub file: String,
    /// The table (a name, or a number as text).
    pub table: String,
    /// The row's number in its table (None: the title finds rows by key, not by number).
    pub row: Option<u32>,
    /// SHA-256 of the row's bytes (None: not known).
    pub sha: Option<[u8; 32]>,
}

/// A car's engine sound: the `EngineSound` record of its sound set (`part` is the
/// record's content ID, `file` its sub, 0). The record names the banks' stored source files.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct SoundRef {
    /// The `EngineSound` record's content ID (`gt2-engine-10014`).
    pub part: String,
    /// The record's sub (0).
    pub file: u32,
}

/// Display names by language: (language tag such as `en-US`, name).
pub type Names = Vec<(String, String)>;

/// A level of detail's switch: drawn while the distance is below `distance_m`; with no distance, the game's own
/// integer rule decides.
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub struct LodSwitch {
    /// Drawn below this distance, meters (None: the rule decides).
    pub distance_m: Option<f32>,
    /// The game's integer rule: 0 = meters only, 1 = GT2's car LOD key, 2 = GT2's trackside key (squared
    /// quarter-meter).
    pub rule: u8,
    /// The game's raw switch value for the rule.
    pub raw: i64,
}

/// How an instance is placed each frame. The discriminant is the stored tag.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Placement {
    World = 0,
    CameraCentred = 1,
    SpriteYaw = 2,
    SpriteScreen = 3,
    CameraAligned = 4,
}

/// A mesh placed: `world = origin + linear * local`.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Instance {
    /// The node's name in the source.
    pub name: String,
    /// The mesh: an index into the owning record's meshes; with [`SHARED`] set, into the course's shared meshes.
    pub mesh: u32,
    /// The placement's origin, meters.
    pub origin: [f64; 3],
    /// The placement's linear part, three columns.
    pub linear: [[f32; 3]; 3],
    /// The paint variant: 0 = the material's base, k = the material's `variants[k - 1]`.
    pub variant: u32,
    /// A color the instance multiplies by (RGBA).
    pub tint: [f32; 4],
    /// Instance flags (drawing switches, such as the alt texture's bit).
    pub flags: u32,
    /// The draw layer bit (0..31).
    pub layer: u32,
    /// How the instance is placed each frame.
    pub placement: Placement,
    /// The level of detail it belongs to (an index into the owner's [`LodSwitch`] list); None = every level.
    pub lod: Option<u8>,
    /// The game's own placement data with no typed shape yet, as written (GT2: the node's `extras` JSON:
    /// trackside LOD ranges, reach, visibility group). Empty when none.
    pub extras: String,
}

/// [`Instance::mesh`] bit: the mesh is one of the course's shared meshes.
pub const SHARED: u32 = 1 << 31;
