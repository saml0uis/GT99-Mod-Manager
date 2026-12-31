//! A course's physics record: road surface, walls, route sections, timing lines, grid, pit lines and route marks.

use crate::format::codec::Codec;

use super::super::origin::Sha;
use super::super::paths::Paths;
use super::{AiLine, SectorSet};

/// A wall: a vertical segment from `a` to `b` facing `normal`, in a route section. Raw units.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Wall {
    /// One end (raw points).
    pub a: [i32; 3],
    /// The other end (raw points).
    pub b: [i32; 3],
    /// The side it faces (x, z; raw): in OVol's frame (-dz, dx) of `b - a` on every title, for most walls the side
    /// away from the road.
    pub normal: [i32; 2],
    /// Its route section.
    pub section: u16,
}

/// A section of the route, as the physics finds the car's place: start plane, distance, neighbors.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct RouteSection {
    /// The previous section (the game's number).
    pub prev: u16,
    /// The next section (the game's number).
    pub next: u16,
    /// The section's start distance, meters.
    pub start_m: f64,
    /// The section's start distance in the game's units.
    pub dist_raw: i64,
    /// A point of the start plane, meters.
    pub plane_point: [f32; 3],
    /// The start plane's normal.
    pub plane_normal: [f32; 3],
}

/// A timing line at a distance along the route.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct TimingLine {
    /// 0 = start / finish, 1 = a split (a point-to-point course's last split is its finish).
    pub kind: u8,
    /// The line's distance along the route, meters.
    pub dist_m: f64,
    /// The distance in the game's units.
    pub raw: i64,
}

/// A course's physics.
#[derive(Codec, Paths, Clone, Debug, PartialEq)]
#[codec(check = crate::format::checks::physics)]
#[paths(no_blank)]
pub struct Physics {
    /// The content ID.
    #[paths(skip)]
    pub id: String,
    /// The route's length, meters.
    pub length_m: f64,
    /// The route's length in the game's units.
    pub length_raw: i64,
    /// Meters per raw point unit (road points, walls, grid).
    pub unit_m: f64,
    /// The road surface's points (raw, exact).
    #[codec(with = crate::format::codec::block)]
    #[paths(skip)]
    pub road_points: Vec<[i32; 3]>,
    /// The road triangles (point indices).
    #[codec(with = crate::format::codec::block)]
    #[paths(skip)]
    pub road_tris: Vec<[u32; 3]>,
    /// Per road triangle: the surface kind (the game's number).
    #[codec(with = crate::format::codec::block)]
    #[paths(skip)]
    pub road_surface: Vec<u8>,
    /// Per road triangle: the game's flags (GT2: the zone bits, bit 1 = pit lane).
    #[codec(with = crate::format::codec::block)]
    #[paths(skip)]
    pub road_flags: Vec<u8>,
    /// Per road triangle: its route section.
    #[codec(with = crate::format::codec::block)]
    #[paths(skip)]
    pub road_section: Vec<u16>,
    /// The walls.
    #[paths(skip)]
    pub walls: Vec<Wall>,
    /// The route sections.
    #[paths(skip)]
    pub sections: Vec<RouteSection>,
    /// Start / finish and split lines.
    pub timing: Vec<TimingLine>,
    /// Grid slots as the game stores them (raw, `grid_unit_m` meters per unit; GT1, GT2).
    pub grid: Vec<[i32; 3]>,
    /// Start points in meters (GT3, GT4; the titles that store floats).
    pub starts: Vec<StartPoint>,
    /// Meters per grid unit.
    pub grid_unit_m: f64,
    /// The grid heading in the game's units (GT1, GT2: 4096 = a turn, 0 along -z, 1024 along +x).
    pub grid_heading_raw: i32,
    /// The AI lines.
    #[paths(skip)]
    pub ai_lines: Vec<AiLine>,
    /// What the title's surface codes and flag bits mean (None: the title's own code knows; GT2).
    #[paths(skip)]
    pub surfaces: Option<Surfaces>,
    /// The route marks (GT3's GTRW; None: the title has none).
    pub route_marks: Option<RouteMarks>,
    /// Which AI lines are the pit lines (GT3; None: the title has none).
    pub pit_lines: Option<PitLines>,
    /// The title's AI file, stored as the course's source file (GT4's `.ad` where its lines are not read yet; None:
    /// the AI lines are above).
    #[paths(skip)]
    pub ai_file: Option<InputRef>,
    /// Every sector line set the disc stores for the course, as stored (unfiltered, in the disc's order): GT3's
    /// markers, GT4's checkpoint sets (with its runway sections' own). Empty: the title has none beyond `timing`
    /// (GT1, GT2), or the record was written before the field (read as empty).
    #[codec(added)]
    pub sector_sets: Vec<SectorSet>,
    /// Per road triangle: how much light reaches it, (a, b), 0..255 for 0..1
    /// (SHADEDATA): a = the sun, b = the open sky (0 in tunnels and under bridges). GT1 and GT2: from the face's shade
    /// class (track face word 1 bits 23..24; the car's light row): class 0 (255, 255), 1 (0, 255), 2 and 3 (0, 0).
    /// GT3: the `GTRW` road vertices' A (+0x0C, the sun) and B (+0x0E, the open sky), u16 with 0xFFFF = 1, the mean of
    /// the triangle's three corners (on the point-light courses, `GTRW` +0x21 = 1, A holds lamp numbers: a = b
    /// there). GT4: the `RNW4` vertices' shade byte (+0x0E, the sun, / 255) and its next byte (+0x0F, the open sky,
    /// low 7 bits / 127; GT4Course RunwayData checkHit), the corners' mean. Empty: none given (own content, records
    /// written before the field); otherwise one pair a triangle.
    #[codec(with = crate::format::codec::block)]
    #[codec(added)]
    #[paths(skip)]
    pub road_shade: Vec<[u8; 2]>,
    /// The course's loose ground is snow (SNOWFX): the title's own course type says so, not a surface
    /// code. GT4: SpecDB `COURSE` +0x10 (getCourseType) = 3, written by GT4 data version 17 (`nursnow`, `icerace` and
    /// their `r_` forms); GT4 stores dirt (code 5) on those roads, and its smoke table `00620348` swaps the dirt
    /// kind's row for its snow row 11 there (SetupEffectParameters). false: every other course, the titles with no
    /// snow course (GT1, GT2, GT3), own content, and records written before the field.
    #[codec(added)]
    #[paths(skip)]
    pub snow: bool,
}

/// A PS1 road face's shade class (GT1 and GT2 track face word 1 bits 23..24, the car light row it gives) as
/// [`Physics::road_shade`]'s (a, b): 0 open (255, 255), 1 out of the sun (0, 255), 2 and 3 out of the sky (0, 0).
pub fn ps1_class_shade(class: u8) -> [u8; 2] {
    match class {
        0 => [255, 255],
        1 => [0, 255],
        _ => [0, 0],
    }
}

/// A ground kind a surface code names.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Tarmac.
    Tarmac,
    /// A kerb.
    Kerb,
    /// Grass.
    Grass,
    /// Gravel.
    Gravel,
    /// Sand.
    Sand,
    /// Dirt.
    Dirt,
    /// Off road.
    Offroad,
    /// Out of bounds.
    OutOfBounds,
    /// No surface.
    Nothing,
    /// Not decoded yet.
    Unknown,
}

/// A surface code's meaning.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceCode {
    /// The game's number (per road triangle, `road_surface`).
    pub code: u8,
    /// What it is.
    pub ground: Ground,
    /// False: the meaning is a lead, not proved.
    pub proved: bool,
}

/// A zone flag's meaning.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The pit lane.
    Pit,
    /// Wet.
    Wet,
    /// Covered (a tunnel or roof).
    Covered,
    /// Not decoded yet: the bit as the title's source holds it.
    Unknown,
}

/// A zone flag bit's meaning.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneBit {
    /// The bit's value in `road_flags`.
    pub bit: u8,
    /// What it marks.
    pub zone: Zone,
}

/// The course's surface codes and flag bits.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Surfaces {
    /// The codes the road uses, by code.
    pub codes: Vec<SurfaceCode>,
    /// The flag bits, by bit.
    pub zones: Vec<ZoneBit>,
}

/// A route mark (GT3: GTRW +0x24).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct RouteMark {
    /// The game's marker type (2 = a line the game reads; 0 / 1 = start / finish copies it never reads;
    /// typed in `Physics.sector_sets`).
    pub kind: u16,
    /// The marker's key, not a side (whatever the field's name says): with type 2, 0 = a timing gate, 1 = a data logger
    /// line (None: the game's 0xFFFF, on types 0 / 1).
    pub side: Option<u16>,
    /// Distance along the lap, meters.
    pub dist_m: f64,
}

/// A start point.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct StartPoint {
    /// Position, meters (x, y, z).
    pub position_m: [f64; 3],
    /// Heading, radians.
    pub heading_rad: f64,
}

/// The route marks (GT3's GTRW).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct RouteMarks {
    /// The marks in the game's order.
    pub marks: Vec<RouteMark>,
}

/// The pit lines among the AI lines (GT3).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PitLines {
    /// The pit lane line's kind (driven in and out).
    pub path: u8,
    /// The pit stop line's kind (entry nodes 0 and 1, then the boxes, exit the last two).
    pub stops: u8,
    /// The first box node, counted back from the stop line's end (GT3: 4, so box i is node n - 4 - i).
    pub first_box_from_end: u8,
}

/// One of the item's own stored source files (its origin's input `index`, which is the source entry `index`).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputRef {
    /// The input's number.
    pub index: u32,
    /// The file's SHA-256.
    pub sha: Sha,
}
