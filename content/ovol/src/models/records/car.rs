//! The v2 car: one common shape for every title. A description, the physics spec, references
//! to the title's own rows (D35a), tuning, the engine sound and the drawing data. Where it came from
//! is its [`Origin`](super::origin::Origin) entry; its textures its [`TexSet`](super::texture::TexSet) entry, both
//! under the same content ID.
//!
//! **The Option rule:** anything a title may lack is an `Option`; `None` = the title has no such value, and
//! game code fills it at run time, never the record. The record holds only the source's real values and the
//! user's `meta` edits.

use crate::format::codec::Codec;

use super::paths::Paths;

use super::draw::DrawFacts;
use super::material::Material;
use super::mesh::Mesh;
use super::model::{Instance, LodSwitch, Names, RowRef, SoundRef};
use super::spec::CarSpec;
use super::tuning::Tuning;

/// A paint: its name and code as the game names them, and the instance variant that draws it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Paint {
    /// The paint's name.
    pub name: String,
    /// The game's paint code (empty when none).
    pub code: String,
    /// The instance variant that draws it.
    pub variant: u32,
}

/// A wheel: its place, its center, its radius when known, and the parts that draw it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Wheel {
    /// The wheel's place: 0 front left, 1 front right, 2 rear left, 3 rear right, more for more axles.
    pub place: u8,
    /// The wheel's center in the car frame, meters.
    pub centre: [f32; 3],
    /// The radius, meters (None: from the meshes).
    pub radius_m: Option<f32>,
    /// The parts that draw it: instance indices of the body set.
    pub parts: Vec<u32>,
}

/// A lamp on the car (head, tail, brake, ...): its kind and position. A GT3 car's full lamp record (axes, sizes,
/// color, exponent, fade) is not stored here; the GT3 adapter reads it from the car's source file at load.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct CarLight {
    /// The lamp kind, in the adapter's numbering.
    pub kind: u8,
    /// The lamp's position in the car frame, meters.
    pub position: [f32; 3],
}

/// A mesh set: meshes, materials and placed meshes. The body is one; a game's real night model (GT2's `.cno` /
/// `.cnp`) is a second, using the same textures entry.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct MeshSet {
    /// The set's meshes.
    pub meshes: Vec<Mesh>,
    /// The set's materials.
    pub materials: Vec<Material>,
    /// The set's placed meshes (levels of detail and wheel parts, by name and level).
    pub parts: Vec<Instance>,
}

/// Road, race or rally car.
#[derive(Codec, Paths, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CarKind {
    /// A road car.
    Road = 0,
    /// A race car.
    Race = 1,
    /// A rally car (GT3's category 2).
    Rally = 2,
}

/// What the car is. Every field but `names` is optional; each is the source's or the player's.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Description {
    /// Display names by language (US English the fallback). Empty only where the converter could not read the
    /// title's strings: the title's install fills it.
    pub names: Names,
    /// Short names by language (menus fall back to `names`).
    pub short_names: Option<Names>,
    /// The grade by language (GT1, GT2; GT3's suffix).
    pub grade: Option<Names>,
    /// The maker: an id in the `Makers` record.
    pub maker: Option<String>,
    /// The model year.
    pub year: Option<u16>,
    /// The price, credits.
    pub price: Option<u32>,
    /// Road, race or rally.
    pub kind: Option<CarKind>,
    /// The road car a race body belongs to (content ID).
    pub variant_of: Option<String>,
    /// The label shown with the name ("A-Spec").
    pub label: Option<String>,
    /// The engine's name.
    pub engine_name: Option<String>,
}

/// What the race-ready GT4 car model needed placed.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VmBlocks {
    /// The model's VM blocks are left out.
    LeftOut = 0,
    /// Drawn at the origin.
    AtOrigin = 1,
    /// Drawn at the wheels.
    AtWheels = 2,
}

/// How the model sits on its wheels (GT4).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Placement {
    /// How far the model is lifted, meters.
    pub lift_m: Option<f64>,
    /// The wheel center's height, meters.
    pub wheel_center_y_m: Option<f64>,
    /// The lowest point of LOD 0, meters.
    pub lod0_lowest_y_m: Option<f64>,
    /// The axles came from the title's rows (else from the model).
    pub axles_from_rows: bool,
    /// Where the VM blocks are drawn.
    pub vm_blocks: VmBlocks,
}

/// The drawn car: everything the renderer needs, built at install; no side files.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Visual {
    /// The levels of detail; an instance's `lod` indexes this.
    pub lods: Vec<LodSwitch>,
    /// The day (or only) mesh set.
    pub body: MeshSet,
    /// The paints, one instance variant each.
    pub paints: Vec<Paint>,
    /// The wheels.
    pub wheels: Vec<Wheel>,
    /// The lamps.
    pub lights: Vec<CarLight>,
    /// The night mesh set, where the title has a real night model.
    pub night: Option<MeshSet>,
    /// How the model sits on its wheels (GT4).
    pub placement: Option<Placement>,
}

/// A car.
#[derive(Codec, Paths, Clone, Debug, PartialEq)]
#[paths(no_blank)]
#[codec(check = crate::format::checks::car_draw)]
pub struct Car {
    /// The content ID (stable).
    #[paths(skip)]
    pub id: String,
    /// What the car is.
    pub description: Description,
    /// The stock car as the physics reads it.
    pub spec: CarSpec,
    /// The title's own rows this car was read from (D35a): references into the stored source files.
    #[paths(skip)]
    pub rows: Vec<RowRef>,
    /// Its own part options and stock parts (None: the title gives it none).
    #[paths(skip)]
    pub tuning: Option<Tuning>,
    /// Its engine sound bank (None: the title gives it none).
    #[paths(skip)]
    pub engine_sound: Option<SoundRef>,
    /// The drawn car.
    #[paths(skip)]
    pub visual: Visual,
    /// How its surfaces take the lights under each paint (None: the title colors paints by texture only, or the
    /// record was written before the field). GT3: the body color of a paint lives here, not in the textures. GT4
    /// (data version 11): the body `MDLS` table, one for every paint.
    #[paths(skip)]
    #[codec(added)]
    pub paint_lighting: Option<PaintLighting>,
    /// The title's own drawing facts, side tables lined up with `visual` (None: the title's install writes
    /// none, or the record was written before the field, and the car draws from `visual` alone).
    #[paths(skip)]
    #[codec(added)]
    pub draw: Option<DrawFacts>,
    /// The title's own facts about the car that the shared description and spec have no field for (None: the
    /// title's install gives none, or the record was written before the field).
    #[codec(added)]
    pub facts: Option<CarFacts>,
    /// The color chip of each paint (RGB, 8 bits a channel), lined up with `visual.paints`, as the title's dealers
    /// show it (A4; None: the title has none, or the record was written before the field).
    #[paths(skip)]
    #[codec(added)]
    pub paint_swatches: Option<Vec<[u8; 3]>>,
}

/// A title's own facts about a car that the shared description and spec have no field for. Each is the disc's value
/// as the title stores it; the presenters read them (GT1 the code, GT3 the race body, GT4 the gear count).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct CarFacts {
    /// The car's code in the title's own car list (GT1: SYSTEM.DAT's five-letter body code, `nr33n`; GT2 kept GT1's
    /// codes for the cars it carried over).
    pub code: Option<String>,
    /// The stock gearbox's forward gears (GT4 GEAR +36). The one count a box whose ratios the title sets from its
    /// top speed setting has: such a box stores its ratios as 0, so `spec.gearbox.ratios` is None.
    pub gear_count: Option<u8>,
    /// The body is the title's racing-modified body (GT3 RACINGMODIFY +16 = 1, the stock row's).
    pub race_body: Option<bool>,
}

/// How a surface takes the lights: the material terms a fixed-function light model multiplies with the lights'
/// colors (GT3: a `GTM1` lighting material, GT4: an `MDLS` +0x40 table entry, 0x50 bytes each; the renderer's
/// parameters ambient, diffuse, specular, emission, shininess).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq)]
pub struct LitMaterial {
    /// Multiplies the lights' ambient color (r, g, b, a).
    pub ambient: [f32; 4],
    /// Multiplies the lights' diffuse color (r, g, b, a): the paint's color on a body material.
    pub diffuse: [f32; 4],
    /// Multiplies the lights' specular color (r, g, b, a).
    pub specular: [f32; 4],
    /// Added (r, g, b, a).
    pub emission: [f32; 4],
    /// The specular exponent (0..128).
    pub shininess: f32,
    /// The emission follows the car's lamps (scaled by how far they are on; GT3 flags bit 0).
    pub lamp: bool,
}

/// A car's lighting materials per mesh set and paint. A drawing material names its lighting material by index
/// (`Material.gs.material`); the paint picks the table.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct PaintLighting {
    /// The body set's tables: `body[p][k]` is lighting material k under paint p (the paint whose `variant` is
    /// p + 1; variant 0 draws with table 0).
    pub body: Vec<Vec<LitMaterial>>,
    /// The night set's tables, as `body` (empty: no night set).
    pub night: Vec<Vec<LitMaterial>>,
}
