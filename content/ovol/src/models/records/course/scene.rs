//! The scene settings of a GT1 or GT2 course: car light, sky, reflection image, parallax layers and what each
//! route section draws.

use crate::format::codec::Codec;

use super::super::paths::Paths;

/// A color as the PS1 GPU stores it: red, green, blue, 8 bits each.
pub type Rgb = [u8; 3];

/// The course's scene settings, read from the title's own data (GT1 and GT2: the course's `crsinfo` and the
/// resident overlay's tables).
#[derive(Codec, Paths, Clone, Debug, PartialEq)]
#[paths(no_blank)]
pub struct Scene {
    /// The course's number in the game's course table (`crsinfo` index).
    pub crs_index: u16,
    /// The game's course flags (`crsinfo` flags; they pick the reflection, [`Reflection`]).
    pub crs_flags: u16,
    /// The car light: palette variants 0, 1, 2 move every color not marked keep toward `rgb` by
    /// `factor_4_12 / 4096` (GTE INTPL; variant 3 is black).
    pub car_light: [CarLightRow; 3],
    /// The sky.
    pub sky: Sky,
    /// The car reflection image.
    pub reflection: Reflection,
    /// The backdrop's split into parallax layers (None: drawn as one layer).
    pub parallax: Option<Parallax>,
    /// What the game draws from each route section.
    pub draw: DrawSections,
}

/// A car-light row.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarLightRow {
    /// The color colors move toward.
    pub rgb: Rgb,
    /// How far, in 4.12 fixed point (4096 = all the way).
    pub factor_4_12: u16,
}

/// The sky model and the fills drawn above and below it.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Sky {
    /// The sky's number in the title's sky table.
    pub index: u16,
    /// The sky model's name (the resident group holds its meshes).
    pub name: String,
    /// The fill above the horizon (a flat, opaque PS1 quad's color, GPU command 0x28).
    pub above: Rgb,
    /// The fill below the horizon (as `above`).
    pub below: Rgb,
}

/// Which car reflection image the course uses.
#[derive(Codec, Paths, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reflection {
    /// Day (the reflection archive's element 3).
    Day,
    /// Dusk (element 4).
    Dusk,
    /// Night (element 5).
    Night,
}

impl Reflection {
    /// The image's element in the title's reflection archive (GT1, GT2: `crstim.arc`).
    pub fn element(self) -> u32 {
        match self {
            Self::Day => 3,
            Self::Dusk => 4,
            Self::Night => 5,
        }
    }
}

/// The backdrop split into layers that scroll at different rates.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Parallax {
    /// The layers, far first.
    pub layers: Vec<ParallaxLayer>,
    /// The backdrop image's scale.
    pub scale: u32,
    /// The backdrop image's size, pixels (width, height).
    pub size: [u32; 2],
}

/// A parallax layer.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct ParallaxLayer {
    /// The layer's name (`far`, `mid`, `near`).
    pub name: String,
    /// The image rows the layer covers: (first, end).
    pub rows: [u32; 2],
}

/// What the game draws with the camera in each route section (GT2's view tables).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct DrawSections {
    /// The drawing cell's length, meters.
    pub cell_m: f32,
    /// The fewest cells drawn ahead.
    pub min_cells: u32,
    /// The spacing of trackside objects, meters.
    pub object_gap_m: f32,
    /// The fewest cells trackside objects are drawn over.
    pub object_min_cells: u32,
    /// Per section: the trackside instance groups drawn (bit g = group g; group 32 is always drawn).
    pub groups: Vec<u32>,
    /// Per section: the sections never drawn with it (overlapping footprints outside its level 0 to 2 list).
    pub hide: Vec<Vec<u32>>,
    /// Per section: the trackside instances drawn, (group, instance).
    pub objects: Vec<Vec<[u32; 2]>>,
}
