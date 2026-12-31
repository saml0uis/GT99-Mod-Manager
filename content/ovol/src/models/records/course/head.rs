//! The course head and its drawing cells: [`Course`], [`Cell`] and what they list.

use crate::format::codec::Codec;

use super::super::material::Material;
use super::super::mesh::Mesh;
use super::super::model::{Instance, LodSwitch, Names};
use super::super::paths::Paths;
use super::{CourseLook, Lighting, Scene, SkyLightRec, TimeOfDay};

/// A drawing cell as the course head lists it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct CellInfo {
    /// Where the cell starts along the route, meters from the start line.
    pub from_m: f32,
    /// Where the cell ends along the route, meters.
    pub to_m: f32,
    /// World bounds of what it draws: (min, max).
    pub bounds: ([f32; 3], [f32; 3]),
    /// Triangles the cell draws.
    pub triangles: u32,
}

/// Meshes and instances drawn together and never streamed.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Group {
    /// The group's name (GT2: the scene file's stem: sky, sprites, parallax, foliage).
    pub name: String,
    /// The group's meshes.
    pub meshes: Vec<Mesh>,
    /// The group's placed meshes.
    pub instances: Vec<Instance>,
}

/// The title's draw order within a plane, for one cell's (`Cell.draw`) or resident group's (`Course.resident_draw`) own
/// meshes (the course draw facts, GT3 and GT4 data versions 9 and 12). GT3 and GT4 draw coplanar faces in program order
/// under a depth test that passes equal depth, so of two faces on one plane the one drawn later shows; a float depth
/// buffer cannot tell them apart. The installer finds them by this rule (faces within 5 mm of each other's
/// plane, normals within 3 degrees, facing the same way, overlapping by more than 2 mm: the later drawn one stands one
/// layer over the highest it covers, at most 14 over its material's) and splits a range where its faces take
/// different layers.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct CellDrawFacts {
    /// Per mesh (index into the cell's or group's `meshes`), per draw range (`Mesh::ranges`): the range's draw layer
    /// over its material's (0: the material's own). An empty list: every range of that mesh at 0; otherwise one entry
    /// a range.
    pub meshes: Vec<Vec<i8>>,
}

impl CellDrawFacts {
    /// The layers of mesh `mesh` with `ranges` draw ranges: None when every range is at 0; an error when the list
    /// does not match the mesh.
    pub fn layers(&self, mesh: usize, ranges: usize) -> Result<Option<&[i8]>, String> {
        match self.meshes.get(mesh) {
            None => Ok(None),
            Some(l) if l.is_empty() => Ok(None),
            Some(l) if l.len() == ranges => Ok(Some(l)),
            Some(l) => Err(format!(
                "draw facts: mesh {mesh} has {} layers for {ranges} ranges",
                l.len()
            )),
        }
    }
}

/// A course head.
#[derive(Codec, Paths, Clone, Debug, PartialEq)]
#[paths(no_blank)]
pub struct Course {
    /// The content ID (GT2: `gt2-<course stem>`).
    #[paths(skip)]
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// The route's length, meters (None: not known for this course).
    pub length_m: Option<f64>,
    /// Every cell.
    #[paths(skip)]
    pub cells: Vec<CellInfo>,
    /// Every material the course's meshes use (cells, shared and resident).
    #[paths(skip)]
    pub materials: Vec<Material>,
    /// Meshes used by more than one cell (an instance names one with [`SHARED`](super::model::SHARED) set).
    #[paths(skip)]
    pub shared: Vec<Mesh>,
    /// Groups always drawn (sky, backdrop, sprites, foliage templates).
    #[paths(skip)]
    pub resident: Vec<Group>,
    /// Levels of detail the instances name.
    #[paths(skip)]
    pub lods: Vec<LodSwitch>,
    /// The scene settings (None: the title has none; GT3 and GT4 courses).
    pub scene: Option<Scene>,
    /// The course's lights, fog, car shadow and lamps (None: the title gives none here; GT1 and GT2 light the cars
    /// through `scene`).
    pub lighting: Option<Lighting>,
    /// The scale the title applies to the whole drawn frame (GT4 Env0 +0x38, 1.999997 to 2.0 as stored on
    /// every course: GT4 draws its frame and then multiplies it by this, and divides the car lights by it when it
    /// loads them, so lit things come out as their lights say and pre-lit things at this scale). None: 1.0 (GT1, GT2
    /// and GT3 have no frame scale; GT3's Env0 +0x38 is its ambient vector), or the record was written before the
    /// field.
    #[codec(added)]
    pub exposure: Option<f32>,
    /// The course's time of day as its title decides it for the cars drawn on it (their body set, reflection map
    /// and light): GT3 `Env0` +0x10 flags (0x80000 dusk, checked first; else 0x8000 night; else
    /// day), GT4 `Env0` car light 0 (no sun: night; the lamps lit, flag bit 15, with the sun under 23 degrees:
    /// dusk; else day). None: the title says it through [`Scene::reflection`] (GT1 and GT2), or the record was
    /// written before the field.
    #[codec(added)]
    pub time: Option<TimeOfDay>,
    /// What the title's own course renderer adds to the cells (GT3, GT4): how its light
    /// and fog reach each material, the visibility lists, the lamp glows. None: GT1 and GT2 courses, own content,
    /// and records written before the field.
    #[codec(added)]
    #[paths(skip)]
    pub look: Option<CourseLook>,
    /// The title's draw order within a plane for each resident group's own meshes (the course draw facts,
    /// [`CellDrawFacts`]; index = the group in `resident`). Empty, or a group past its end: none given (GT1, GT2, own
    /// content, records written before the field, groups the title does not order).
    #[codec(added)]
    #[paths(skip)]
    pub resident_draw: Vec<CellDrawFacts>,
    /// The title's own levels for how its shade under a car moves the car's light ([`SkyLightRec`];
    /// GT3 data version 11, GT4 data version 15). None: GT1, GT2 and own content (their shade
    /// is the road's class alone), and records written before the field.
    #[codec(added)]
    #[paths(skip)]
    pub sky_light: Option<SkyLightRec>,
}

/// A drawing cell.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Cell {
    /// The cell's number along the route (the entry's sub number).
    pub index: u32,
    /// The meshes only this cell uses.
    pub meshes: Vec<Mesh>,
    /// The cell's placed meshes (a mesh index with the `SHARED` bit points into the head's shared meshes).
    pub instances: Vec<Instance>,
    /// The title's draw order within a plane for the cell's own meshes (the course draw facts, [`CellDrawFacts`]).
    /// None: none given (GT1, GT2, own content, records written before the field).
    #[codec(added)]
    pub draw: Option<CellDrawFacts>,
}
