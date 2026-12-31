//! A title's own drawing facts: side tables beside a car's shared drawing fields, so a
//! title's draw program can draw the car as its game did. The shared fields (`Visual`) stay the plain fallback: a
//! record written before `Car.draw` existed reads `None` and draws as it did.
//!
//! The tables line up by index with the tables they describe: [`SetFacts::materials`] with `MeshSet::materials`,
//! [`SetFacts::parts`] with `MeshSet::parts`, [`SetFacts::meshes`] with `MeshSet::meshes` (and each mesh's ranges),
//! [`DrawFacts::lods`] with `Visual::lods`. `Car`'s check (`format::checks::car_draw`) refuses a record whose
//! tables do not line up.
//!
//! Facts are the game's, as read: a register the reader does not trace is `None` ("not traced"), never a guess. The
//! decisions (what to cut, split, leave out, how to place) are the title's draw program's (`draw`).

use crate::format::codec::Codec;

use super::car::MeshSet;

/// Whose draw program a record's facts are for.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DrawTitle {
    /// No title's program: the shared fields only.
    Plain = 0,
    /// Gran Turismo (PS1).
    Gt1 = 1,
    /// Gran Turismo 2 (PS1).
    Gt2 = 2,
    /// Gran Turismo 3 (PS2).
    Gt3 = 3,
    /// Gran Turismo 4 (PS2).
    Gt4 = 4,
}

/// A car's drawing facts (`Car.draw`).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct DrawFacts {
    /// Whose draw program the facts are for.
    pub title: DrawTitle,
    /// The native draw states, each once: [`StateRun::state`] indexes this.
    pub states: Vec<NativeState>,
    /// The body set's facts (`Visual::body`).
    pub body: SetFacts,
    /// The night set's facts (`Visual::night`; None exactly when it has none).
    pub night: Option<SetFacts>,
    /// The title's level of detail law per level (`Visual::lods`).
    pub lods: Vec<LodLaw>,
    /// What the wheel placement is computed from (None: the title gives no axles for the car).
    pub wheels: Option<WheelInputs>,
    /// The lamps' full records (`Visual::lights`; empty: not read for this title yet).
    pub lamps: Vec<LampFacts>,
}

/// One mesh set's facts, and the meshes the shared set leaves out.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct SetFacts {
    /// The switch cases the set's walk takes (GT4 night set: variable 7 case 1, the lamps lit). Empty: every switch
    /// at case 0.
    pub cases: Vec<SwitchCase>,
    /// Per material of the set.
    pub materials: Vec<MaterialFacts>,
    /// Per placed mesh of the set.
    pub parts: Vec<PartFacts>,
    /// Per mesh of the set.
    pub meshes: Vec<MeshFacts>,
    /// The passes the shared set leaves out (GT4: the light-shadow hull, the sheen, the frame-alpha masks) as
    /// ordinary meshes, materials and placed meshes; their textures follow the shared ones in the car's `TexSet`.
    /// The plain path never draws them.
    pub extra: MeshSet,
    /// Per material of `extra`.
    pub extra_materials: Vec<MaterialFacts>,
    /// Per placed mesh of `extra`.
    pub extra_parts: Vec<PartFacts>,
    /// Per mesh of `extra`.
    pub extra_meshes: Vec<MeshFacts>,
}

/// A switch case a program walk took: variable `var` at case `case`.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SwitchCase {
    /// The switch variable (GT4: 0 the brake lamps, 7 the lamps lit, 11..14 the wheel scopes).
    pub var: u16,
    /// The case taken.
    pub case: u8,
}

/// A material's facts.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct MaterialFacts {
    /// The material is drawn only under this switch case (GT4: the brake lamps; its alt texture swaps the state
    /// in). None: in every state.
    pub when: Option<SwitchCase>,
    /// The texel alpha of its own source picture (None: untextured).
    pub texels: Option<TexelAlpha>,
}

/// A source picture's texel alpha, as the title's reader decodes it (GS alpha x 2, 0..255; 255 everywhere when the
/// texture's TCC is 0).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TexelAlpha {
    /// The lowest texel alpha.
    pub min: u8,
    /// The highest texel alpha.
    pub max: u8,
    /// Texels under half alpha (GS alpha under 0x40), counted before TCC.
    pub clear: u32,
    /// Texels from half alpha to just under full (GS alpha 0x40 to 0x7B), counted before TCC.
    pub partial: u32,
}

/// A placed mesh's facts.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct PartFacts {
    /// What the part is in the game's drawing.
    pub role: PartRole,
    /// The title's model set it was walked from (GT4: the CAR4 slot, 2 the body, 4 the wheel, 7 / 8 the tires).
    pub source: Option<u8>,
    /// The switch cases its walk took beside the set's own (GT4: variable 0 the brake lamps; the wheel scopes
    /// 11..14 for the parts drawn at a wheel).
    pub cases: Vec<SwitchCase>,
}

/// What a placed mesh is in the game's drawing.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartRole {
    /// The body (a level of detail).
    Body,
    /// Windows.
    Window,
    /// Decals over the body.
    Decal,
    /// The light-shadow hull: drawn sheared onto the ground along the light (GT3 node 1, GT4 body model 1).
    LightShadowHull,
    /// The contact shadow under the car (GT3 node 6, GT4 body model 2).
    ContactShadow,
    /// A wheel's rim.
    Rim,
    /// A tire.
    Tire,
    /// A tire's tread strip.
    Tread,
    /// A wheel hub.
    Hub,
    /// A brake disc and caliper.
    Brake,
    /// A brake's added glow.
    BrakeGlow,
    /// A lamp's glow.
    LampGlow,
    /// A headlamp's light on the road.
    HeadlampPool,
    /// A sky.
    Sky,
    /// A backdrop.
    Backdrop,
    /// The mirror's sky.
    MirrorSky,
    /// A mesh drawn only in the mirror.
    MirrorMesh,
    /// A billboard.
    Billboard,
    /// A glow.
    Glow,
    /// Scenery drawn into a reflection.
    ReflectionScenery,
    /// The road reflection's mask.
    RoadReflectionMask,
    /// Drawn after the cars.
    AfterCars,
    /// A sheen pass weighted by the frame's alpha (GT4 ALPHA C = Ad).
    Sheen,
    /// A pass that writes only the frame's alpha (GT4 FBMSK 0x00FFFFFF).
    Mask,
    /// An environment map pass.
    EnvironmentPass,
    /// Another role, in the title's numbering.
    Other(u16),
}

/// A mesh's facts.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct MeshFacts {
    /// Per range of the mesh (`Mesh::ranges`).
    pub ranges: Vec<RangeFacts>,
    /// Per triangle, the PS1 titles' sort and face keys (None: the title has none, GT3 and GT4).
    #[codec(with = crate::format::codec::block_opt)]
    pub face_keys: Option<Vec<u32>>,
}

/// A range's facts: the game's draws its triangles came from, in the range's order.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct RangeFacts {
    /// The draws, one after the other: their triangle counts add up to the range's.
    pub runs: Vec<StateRun>,
}

/// One draw's triangles in a range.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateRun {
    /// Its triangles.
    pub triangles: u32,
    /// Its native state (an index into [`DrawFacts::states`]).
    pub state: u32,
    /// The model of its model set (GT4: 0 the body, 1 the hull's model, 2 the contact shadow).
    pub model: u8,
    /// The draw's place in its program walk (program order: 0 first).
    pub draw: u32,
    /// The batch within the draw's shape.
    pub batch: u16,
    /// Which of the draw's texels the range draws.
    pub texels: TexelPart,
}

/// Which texels of a draw a range draws: all of them, or one side of a split the installer made for the shared
/// fields (GT4: a blend under a test that passes only full alpha is opaque where it passes).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TexelPart {
    /// Every texel.
    Whole = 0,
    /// The texels that pass the alpha test.
    Passing = 1,
    /// The texels that fail the alpha test (drawn by the fail mode).
    Failing = 2,
}

/// A draw's native state.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeState {
    /// The PS1 GPU's (GT1, GT2).
    Ps1(Ps1State),
    /// The PS2 GS's (GT3, GT4).
    Gs(GsState),
}

/// A PS1 primitive's state.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ps1State {
    /// The semi-transparency mode ABR 0..3 when the primitive is semi-transparent.
    pub semi: Option<u8>,
    /// A raw texture (the vertex color ignored).
    pub raw: bool,
    /// Back faces culled.
    pub cull: bool,
}

/// The GS registers as the program left them for a draw, not interpreted.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GsState {
    /// PRIM as the batch's GIF tag sets it (11 bits; bit 6 ABE). None: the tag does not set PRIM (its PRE bit
    /// clear).
    pub prim: Option<u16>,
    /// ALPHA's low byte: A bits 0-1, B 2-3, C 4-5, D 6-7 (`(A - B) C + D`, 0 Cs / As, 1 Cd / Ad, 2 zero / FIX).
    pub alpha: u8,
    /// ALPHA's FIX.
    pub fix: u8,
    /// TEST.
    pub test: GsTest,
    /// FRAME's FBMSK (bits set are not written).
    pub fbmsk: u32,
    /// ZBUF's ZMSK (depth writes off).
    pub zmsk: bool,
    /// The texture's TEX0 TCC and TFX (None: untextured).
    pub tex: Option<GsTex>,
    /// The shape's chunk kind (None: not traced).
    pub kind: Option<u8>,
    /// The VU1 lighting program (None: not traced).
    pub light_program: Option<u8>,
    /// What the batch's vertices carry, which the VU1 program lights or passes through.
    pub vertex: GsVertex,
    /// What the texel alpha means for this draw.
    pub texel_alpha: TexelMeaning,
}

/// The GS TEST register as a draw has it.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GsTest {
    /// ATE: the alpha test on.
    pub ate: bool,
    /// ATST: the method (0 NEVER, 1 ALWAYS, 2 LESS, 3 LEQUAL, 4 EQUAL, 5 GEQUAL, 6 GREATER, 7 NOTEQUAL).
    pub atst: u8,
    /// AREF.
    pub aref: u8,
    /// AFAIL (0 KEEP, 1 FB_ONLY, 2 ZB_ONLY, 3 RGB_ONLY). None: the program does not set it (the entry state's, not
    /// traced).
    pub afail: Option<u8>,
    /// DATE: the destination alpha test (None: not traced).
    pub date: Option<bool>,
    /// DATM (None: not traced).
    pub datm: Option<bool>,
    /// ZTE (None: not traced).
    pub zte: Option<bool>,
    /// ZTST (None: not traced).
    pub ztst: Option<u8>,
}

/// A texture's TEX0 fields the draw uses.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GsTex {
    /// TCC: the texel alpha is used (else the texture is opaque).
    pub tcc: bool,
    /// TFX: 0 MODULATE, 1 DECAL, 2 HIGHLIGHT, 3 HIGHLIGHT2.
    pub tfx: u8,
}

/// What a GS batch's vertices carry.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum GsVertex {
    /// Positions only.
    Plain = 0,
    /// Normals (lit by the program's lights).
    Normals = 1,
    /// Vertex colors (pre-lit).
    Colors = 2,
    /// Both.
    Both = 3,
}

/// What a draw's texel alpha means.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TexelMeaning {
    /// Not traced.
    Unknown = 0,
    /// Coverage: the test cuts the texel.
    Coverage = 1,
    /// A reflection weight a later pass reads from the frame's alpha.
    ReflectionWeight = 2,
    /// The blend's weight.
    BlendWeight = 3,
    /// Not used.
    Unused = 4,
}

/// A level of detail's law, in the title's terms.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum LodLaw {
    /// GT2's car key: drawn while `(640 d / H)^2` is under `key`.
    Gt2Key {
        /// The key.
        key: u32,
    },
    /// GT1's car key.
    Gt1Key {
        /// The key.
        key: u32,
    },
    /// The GS titles' program LOD switch (op 0x07): the level taken at every switch the walk meets.
    GsSphere {
        /// The level taken.
        level: u8,
        /// The switches met on the walks at this level, each once.
        switches: Vec<LodOp>,
        /// The distance the projected size is measured against (None: not traced).
        lod_dist: Option<f32>,
    },
    /// A course's visibility list.
    List {
        /// The list.
        list: u16,
    },
    /// Drawn between two distances.
    Distance {
        /// The nearest, meters.
        near_m: f32,
        /// The farthest, meters.
        far_m: f32,
    },
}

/// One LOD switch op as the program stores it.
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub struct LodOp {
    /// The model whose program holds it.
    pub model: u8,
    /// Its four floats as stored (a bounding sphere on GT3: center and radius; meaning not proved).
    pub operands: [f32; 4],
    /// Its levels.
    pub levels: u8,
}

/// Where a wheel's origin is in its model.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WheelOrigin {
    /// On the wheel's outer face (GT1, GT3, GT4).
    OuterFace = 0,
    /// At the wheel's center.
    Centre = 1,
}

/// What a title computes its wheel placement from, front and rear axle.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct WheelInputs {
    /// The axles' z in the car frame, meters.
    pub axle_z_m: [f32; 2],
    /// The tread radius, meters.
    pub tire_radius_m: [f32; 2],
    /// The tire width, meters.
    pub tire_width_m: [f32; 2],
    /// The rim radius, meters.
    pub rim_radius_m: [f32; 2],
    /// Half the tread, meters.
    pub half_tread_m: [f32; 2],
    /// The hub's inset per side, meters.
    pub hub_inset_m: [f32; 2],
    /// The stock ride height, meters (None: the title gives none for the car).
    pub ride_height_m: Option<[f32; 2]>,
    /// The camber, radians (None: not traced).
    pub camber_rad: Option<[f32; 2]>,
    /// Where the wheel models' origin is.
    pub origin: WheelOrigin,
    /// The title's placement rule by name (GT4: `gt4-game`, `gt4-legacy13`).
    pub rule: String,
}

/// A lamp's full record.
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub struct LampFacts {
    /// Its two axes.
    pub axes: [[f32; 3]; 2],
    /// Its sizes along them.
    pub size: [f32; 2],
    /// Its color (r, g, b, a).
    pub color: [f32; 4],
    /// Its falloff exponent.
    pub exponent: f32,
    /// Its fade.
    pub fade: f32,
}
