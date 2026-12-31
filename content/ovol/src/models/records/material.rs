//! Materials: base color and texture, paint variants and a paint slot, a small physical parameter set, and the
//! drawing rules a game's look needs. No baked light: the renderer lights every material.
//!
//! Fieldless enums carry their stored tag as their discriminant; the variants of [`Alpha`] are stored with a `u8` tag
//! in declaration order (0, 1, 2).

use crate::format::codec::Codec;

use super::texture::TexRef;

/// Texture sampling.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sampler {
    /// Nearest, no mips (PS1 texels).
    Nearest = 0,
    /// Linear with mips.
    Smooth = 1,
}

/// Texture wrap on one axis.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Wrap {
    Clamp = 0,
    Repeat = 1,
    Mirror = 2,
}

/// A blend mode (PS1 modes included).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Blend {
    Alpha = 0,
    Average = 1,
    Add = 2,
    Subtract = 3,
    AddQuarter = 4,
    Darken = 5,
    Premultiplied = 6,
}

/// How a material's alpha applies.
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    /// Opaque.
    Opaque,
    /// Texels under the cutoff are not drawn.
    Clip {
        /// The alpha below which a texel is dropped.
        cutoff: f32,
    },
    /// Blended.
    Blend {
        /// The blend mode.
        mode: Blend,
        /// Only texels with the PS1 STP bit blend.
        stp: bool,
    },
}

/// How vertex colors apply.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VertexColor {
    Ignore = 0,
    Modulate = 1,
    /// Times 2: 0.5 is neutral (PS1).
    Ps1 = 2,
}

/// Where a PS1 face sorts in the ordering table.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SortRule {
    Corners = 0,
    Point = 1,
    Nearest = 2,
}

/// PS1 faces sorted as an ordering table sorts them (GT1 and GT2 looks).
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub struct Ps1Sort {
    /// The back side's color (None: back faces culled or drawn as the front).
    pub back: Option<[f32; 3]>,
    /// Where a face sorts: its corners, a point, or the nearest corner.
    pub rule: SortRule,
    /// Sort bias, meters.
    pub bias: f32,
    /// The front is counter-clockwise on the screen (in OVol's right-handed world frame).
    pub front_ccw: bool,
    /// Back faces culled.
    pub cull: bool,
    /// The back side sorts at its farthest corner too.
    pub back_far: bool,
}

/// A texture swapped in while an instance flag is set (brake lamps).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Alt {
    /// The instance flag bit that swaps it in (GT2: 1 = braking).
    pub when_flag: u32,
    /// The swapped-in base texture (None: keep the material's).
    pub texture: Option<TexRef>,
    /// The swapped-in paint variants (as the material's variants).
    pub variants: Vec<TexRef>,
}

/// Which texels a light row moves (GT2's palette light; 1 = lit), for the base texture, its variants and the alt
/// texture.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct LightMask {
    /// The mask of the base texture.
    pub texture: Option<TexRef>,
    /// The masks of the paint variants.
    pub variants: Vec<TexRef>,
    /// The mask of the alt texture.
    pub alt: Option<TexRef>,
    /// The masks of the alt texture's variants.
    pub alt_variants: Vec<TexRef>,
}

/// What a car's draw layer holds (GT2: from the layer rank and the brake flag; the stored code is the
/// discriminant).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LayerKind {
    /// The base surface: never moved.
    Body = 1,
    /// Drawn under the faces over it (GT2's black inner panels).
    Inner = 2,
    /// Drawn over the faces under it (lettering, badges, grilles).
    Decal = 3,
    /// A decal with the brake flag (lamp lenses).
    Lamp = 4,
    /// No layer treatment.
    Plain = 5,
}

/// A course material's own settings (the renderer's additions; zero on every disc material).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct CourseMaterial {
    /// The ground detail's strength (0: none).
    pub ground_detail: f32,
    /// The ground detail's classes (bits: grass, dirt, road).
    pub ground_detail_kinds: u8,
    /// How much the street lamps light it (0: not).
    pub lamp: f32,
    /// The volumetric foliage strength (0: none).
    pub foliage: f32,
    /// The foliage proxy's parameters.
    pub foliage_proxy: [f32; 4],
}

/// A PS2 GS blend equation, stored as the ALPHA register value the game's node program writes.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GsBlend {
    /// `(Cs - Cd) x As + Cd`: alpha blend.
    Alpha = 0x44,
    /// `Cs x As + Cd`: additive.
    Add = 0x48,
    /// `Cs x Ad + Cd`: added, weighted by the frame's destination alpha (GT3's specular pass).
    DestAlphaAdd = 0x58,
}

/// How a packet's pixels combine, as the game sets it.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GsMode {
    /// PRIM.ABE off, no alpha test.
    Opaque,
    /// PRIM.ABE off, alpha test on: texels with alpha under `cutoff` / 255 are dropped (GT3: the texel alpha is the GS
    /// alpha x 2, so TEST GREATER r keeps from 2r + 2 and GEQUAL r from 2r; the shared clip is `(cutoff - 0.5) / 255`).
    AlphaTest {
        /// The lowest texel alpha the test keeps, in 1/255.
        cutoff: u8,
    },
    /// PRIM.ABE on with this equation.
    Blend {
        /// The equation.
        equation: GsBlend,
    },
}

/// A packet's GS draw state as the game's node program sets it (GT3, from gt3-decomp `modelset_exec`; GT4's states
/// stay in the material name until decoded). The shared fields (`alpha`, `depth_write`) say how this renderer draws
/// the material; these say what the game set, and the two can differ (GT3 brake lenses: blended in GT3,
/// alpha-clipped here).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Gs {
    /// Blend or alpha test (None: the source names neither).
    pub mode: Option<GsMode>,
    /// ZMSK set (op 0x25): no depth writes.
    pub depth_masked: bool,
    /// FBMSK 0xFF000000 (op 0x24): writes RGB only, keeps the frame's alpha.
    pub color_only: bool,
    /// A specular glint (chunk kind 4, drawn as the specular pass).
    pub glint: bool,
    /// The lighting material (Ma, Md, Ms, Me, shininess) in the paint's material set (texture word bits 9..15,
    /// minus 1): an index into the car's `paint_lighting` table of the paint (`CarModel::draw` selects the model's
    /// material set by the paint).
    pub material: Option<u8>,
    /// The environment-map reflection rows (ENV_B00, ENV_B10) when not GT3's usual (1, 0.8).
    pub env_rows: Option<[f32; 2]>,
}

/// A material.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Material {
    /// The source's material name. GT4 course records carry the source's GS state in it: `#B` / `#A` (blend, add),
    /// `#U` and `#z` (no depth write), `#C` (single sided: GT4 culls the shapes' other face; GT4 data version 14).
    /// GT3's states are typed in `gs`.
    pub name: String,
    /// The base color (RGBA, multiplies the texture). GT3 and GT4 course records hold the GS scale 255 / 128 in RGB.
    pub base_color: [f32; 4],
    /// The base texture (None: untextured).
    pub texture: Option<TexRef>,
    /// Paint variants: an instance's variant k >= 1 picks `variants[k - 1]`.
    pub variants: Vec<TexRef>,
    /// The car paint slot this material takes its color from (None: not painted).
    pub paint_slot: Option<u8>,
    /// Gloss, 0..1 (None: the source gives none; no disc material has one).
    pub gloss: Option<f32>,
    /// Metalness, 0..1 (None: the source gives none).
    pub metal: Option<f32>,
    /// Clear-coat strength, 0..1 (None: the source gives none).
    pub clear_coat: Option<f32>,
    /// Nearest (PS1 texels) or smooth.
    pub sampler: Sampler,
    /// Wrap per axis (u, v). GT3 and GT4: the texture's GS CLAMP mode (repeat and region repeat repeat, clamp and region
    /// clamp clamp; course materials from GT3 data version 10 and GT4 data version 13, car materials from 18 and 22);
    /// clamp before those and elsewhere.
    pub wrap: [Wrap; 2],
    /// Opaque, alpha clip or a blend mode.
    pub alpha: Alpha,
    /// How vertex colors apply.
    pub vertex_color: VertexColor,
    /// Drawn from both sides. GT4 course materials: two-sided except the `#C` copies holding the faces of shapes
    /// GT4's programs draw with one face culled (GT4 data version 14; every one two-sided before).
    pub double_sided: bool,
    /// Depth writes forced on or off (None: by the alpha mode).
    pub depth_write: Option<bool>,
    /// Sphere-map reflection: (texture, strength).
    pub reflection: Option<(TexRef, f32)>,
    /// Emissive color while an instance flag is set: (color, flag; 0 = always).
    pub emissive: Option<([f32; 3], u32)>,
    /// A texture swapped in while an instance flag is set (brake lamps).
    pub alt: Option<Alt>,
    /// Which texels the palette light moves (GT2 car light rows).
    pub light: Option<LightMask>,
    /// The draw layer within a car (GT2 decals and inner panels).
    pub draw_layer: i8,
    /// What the draw layer holds (None: not said, the scene's materials; GT2 cars say it).
    pub layer_kind: Option<LayerKind>,
    /// Sorted as a PS1 ordering table sorts (GT1 and GT2 faces).
    pub ps1_sort: Option<Ps1Sort>,
    /// The course-only settings (None: none set; no disc material sets any).
    pub course: Option<CourseMaterial>,
    /// The game's GS draw state (GT3).
    pub gs: Option<Gs>,
    /// Drawn self-lit, unlit and left out of the course car light. This engine's rule, not the title's: a GT3 eve or
    /// night packet whose material emits (Me >= 0.5) and has no brake flag.
    pub self_lit: bool,
    /// Drawn only while braking (true) or only while not (false); None: always (GT3's op 0x06 switch on
    /// `brakeLamps`).
    pub when_braking: Option<bool>,
}
