//! What a title's own course renderer adds to the cells (GT3, GT4): how light and fog reach each material, the
//! visibility lists, the lamp glows and the levels of the shade under a car.

use crate::format::codec::Codec;

/// A course's own levels for the shade under a car (GT3 and GT4 `Env0` +0xAB0..+0xACC and GT4 +0xEF0, as stored). The
/// shade itself is the road's ([`Physics::road_shade`]: a, the sun reaching the road, and b, the open sky reaching
/// it, each 0..1 under the car).
///
/// * The light shadow's factor (GT3 `ShadowRoad`, GT4 003983E0, the same law):
///   F = (`shadow[1]` + (`shadow[0]` - `shadow[1]`) a) b.
/// * Each car light term (GT4 00398210 -> 00397FF8, every car light block's ambient, diffuse and specular
///   color): scaled by K + (1 - K) b (1 - (1 - a) (1 - S)), with S = `no_sun` (the level where the sky reaches but
///   the sun does not: a = 0, b = 1) and K = `no_sky` (the level with no sky: b = 0). Open road (a = b = 1): 1.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyLightRec {
    /// The light shadow's F on the lit road and in shade: `Env0` +0xAB0, +0xAB8.
    pub shadow: [f32; 2],
    /// Per car light term (ambient, diffuse, specular), the level with no sun: `Env0` +0xAC8, +0xAB4, +0xAC0 (GT4's
    /// roles; GT3 stores the same block, its reader not traced).
    pub no_sun: [f32; 3],
    /// Per car light term (ambient, diffuse, specular), the level with no sky: `Env0` +0xACC, +0xABC, +0xAC4.
    pub no_sky: [f32; 3],
    /// The car ambient color as stored (GT4 `Env0` +0xEF0, RGBA; 0040A1D0 hands it to the car renderer divided
    /// by the frame scale `Course::exposure`, alpha as is). None: GT3 (no such block read).
    pub ambient: Option<[f32; 4]>,
}

impl SkyLightRec {
    /// The scale of one car light term (0 ambient, 1 diffuse, 2 specular) under shade (a, b), each 0..1.
    pub fn term(&self, term: usize, a: f32, b: f32) -> f32 {
        let (s, k) = (self.no_sun[term.min(2)], self.no_sky[term.min(2)]);
        k + (1.0 - k) * b * (1.0 - (1.0 - a) * (1.0 - s))
    }

    /// The light shadow's factor F under shade (a, b), each 0..1.
    #[cfg(test)]
    pub(crate) fn shadow_factor(&self, a: f32, b: f32) -> f32 {
        (self.shadow[1] + (self.shadow[0] - self.shadow[1]) * a) * b
    }
}

/// How a course's light and fog reach one of its materials (GT3, GT4).
#[derive(Codec, Clone, Copy, Debug, PartialEq)]
pub enum MaterialLight {
    /// Drawn as stored, no fog: the sky and the backdrop (GT3 and GT4 draw them with fog off or at a hundredth of
    /// their distance).
    Sky,
    /// Pre-lit: the vertex colors are the light; fogged.
    Prelit,
    /// Lit per vertex by the course's scene lights (`Lighting.scene_lights` that are on; GT3's kind 1 packets, GT4's
    /// lit shapes, both carry normals and no colors); fogged.
    Lit(LitTerms),
}

/// A lit material's terms (GT3 / GT4 GTM1 material rows; VU1 lit program): per channel `scale (emission + ambient x
/// sum La + sum diffuse x Ld x max(N . L, 0))`, clamped to 255 / 128 (the GS's 0..255 over 0x80 = 1.0); the specular
/// part `scale specular x Ls x max(N . H, 0)^power` (H halfway to an infinite viewer) is GT4's only.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq)]
pub struct LitTerms {
    /// Ma.
    pub ambient: [f32; 3],
    /// Md.
    pub diffuse: [f32; 3],
    /// Me.
    pub emission: [f32; 3],
    /// Ms, as stored (GT3 stores it too; the specular part is not drawn yet).
    pub specular: [f32; 3],
    /// The specular exponent.
    pub power: f32,
    /// The color scale: 1, or 255 / 128 where the shape's flags ask for it (bit 8).
    pub scale: f32,
}

/// One visibility grid (`Vls0`; GT4 0x08 / 0x0C; GT3 stores them in slots 2 / 3, not read yet): the camera's place
/// picks a cell of the grid, the cell's point nearest the camera picks a list of the course model's models, and only
/// those are drawn
/// (GT4 `VisionList::getVoronoi`). In the course file's frame, which the course's cells share.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct VisGrid {
    /// Cells along x and z.
    pub cells_xz: [u16; 2],
    /// The grid's corner (x, z), meters.
    pub origin: [f32; 2],
    /// The grid's size (x, z), meters.
    pub extent: [f32; 2],
    /// As stored: 1 / extent (x, z).
    pub inverse: [f32; 2],
    /// Per cell (row-major, z rows): its points, indices into `points`.
    pub cells: Vec<Vec<u32>>,
    /// The points: their list (an index into `lists`) and place (x, y, z), meters.
    pub points: Vec<(u32, [f32; 3])>,
    /// The model lists: model numbers of the course model (GT4: `Instance.extras` `gt4_model`).
    pub lists: Vec<Vec<u16>>,
}

/// A course's visibility lists.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Visibility {
    /// The main view's (GT4 0x08).
    pub main: VisGrid,
    /// The rear-view mirror's (GT4 0x0C; None: not stored).
    pub mirror: Option<VisGrid>,
}

/// A lamp glow (`GTFX`, GT4 0x74; stored when Env0 flag bit 21 is set; not drawn yet).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    /// Its kind: an index into `CourseLook.glow_kinds`.
    pub kind: u8,
    /// The model whose list holds it (drawn when the visibility list draws that model).
    pub model: u16,
    /// Place, meters.
    pub at: [f32; 3],
    /// The way it faces.
    pub facing: [f32; 3],
    /// Its blink phase.
    pub phase: f32,
}

/// A kind of lamp glow (Env0 +0xC60 + 0x40 i).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq)]
pub struct GlowKind {
    /// Color (r, g, b).
    pub color: [f32; 3],
    /// Intensity.
    pub intensity: f32,
    /// The glow's size.
    pub glow: f32,
    /// The halo's size.
    pub halo: f32,
    /// The halo's gain.
    pub halo_gain: f32,
    /// The facing exponent.
    pub exponent: f32,
    /// Attenuation (constant, linear, quadratic).
    pub attenuation: [f32; 3],
    /// The farthest distance drawn, meters.
    pub max_m: f32,
    /// The occlusion box's size.
    pub occlusion: f32,
    /// The blink period, seconds (0: steady).
    pub blink_s: f32,
}

/// What the title's own course renderer adds to the cells (GT3, GT4). The extra drawing sets are resident groups of
/// the course head, by name: `backdrop` (drawn after the sky, before the depth clear), `after-cars` (GT4 draws it
/// after the cars; drawn with the course here) and `billboards` (`Placement::SpriteYaw`).
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct CourseLook {
    /// Per material of `Course.materials`, in order: how the course's light and fog reach it.
    pub materials: Vec<MaterialLight>,
    /// The visibility lists (None: not stored, every model drawn).
    pub visibility: Option<Visibility>,
    /// The lamp glows (empty: none, or the course does not draw them).
    pub glows: Vec<Glow>,
    /// The kinds of lamp glow `glows` index.
    pub glow_kinds: Vec<GlowKind>,
}
