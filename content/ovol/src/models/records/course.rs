//! The course records.
//!
//! * [`Course`] (kind Course, resident): identity, the route's drawing cells, every material, the meshes more than
//!   one cell uses, the groups always drawn, the scene settings ([`Scene`]: GT1 and GT2 courses).
//! * [`Cell`] (kind Cell, one entry per cell, the streaming unit): the drawing data of one stretch of the route.
//! * [`Physics`] (kind Physics, loaded whole before the race): road surface (with the title's surface codes), walls,
//!   route sections, timing lines, the grid, AI lines, GT3's route marks and pit lines, GT4's AI file by reference,
//!   and every sector line the disc stores ([`SectorSet`]: GT3's markers, GT4's checkpoint sets).
//!
//! Where the course came from is its [`Origin`](super::origin::Origin). Converter reports are not kept.
//!
//! Textures are the course's [`TexSet`](super::texture::TexSet) entry under the same content ID.
//!
//! Every type is named through this module. The files under it hold one part each: the head and its cells, the
//! scene settings, the lighting, the title renderer's additions, the physics record, the AI line, the sector
//! lines, and the seating of walls on the road.

mod ai_line;
mod head;
mod lighting;
mod look;
mod physics;
mod scene;
mod seat_walls;
mod sectors;

pub use ai_line::{AiArc, AiLine, AiNode};
pub use head::{Cell, CellDrawFacts, CellInfo, Course, Group};
pub use lighting::{Fog, Lamp, LampKind, Light, Lighting, TimeOfDay};
pub use look::{CourseLook, Glow, GlowKind, LitTerms, MaterialLight, SkyLightRec, VisGrid, Visibility};
pub use physics::{
    Ground, InputRef, Physics, PitLines, RouteMark, RouteMarks, RouteSection, StartPoint, SurfaceCode, Surfaces,
    TimingLine, Wall, Zone, ZoneBit, ps1_class_shade,
};
pub use scene::{CarLightRow, DrawSections, Parallax, ParallaxLayer, Reflection, Rgb, Scene, Sky};
pub use sectors::{SectorKind, SectorLine, SectorSet};

#[cfg(test)]
mod tests;
