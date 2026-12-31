//! The records' checks, run after the derived decode (`#[codec(check = ...)]`).
//! Arithmetic is widened or checked so damaged sizes give an error, not an overflow.

use super::Error;
use crate::models::records::car::{Car, MeshSet};
use crate::models::records::course::Physics;
use crate::models::records::draw::{MaterialFacts, MeshFacts, PartFacts, SetFacts};
use crate::models::records::gt2_classic::Gt2Classic;
use crate::models::records::mesh::{Colors, Indices, Mesh, Positions};
use crate::models::records::texture::{BcFormat, Pixels, Texture};
use crate::models::records::ui2d::{Rect, Ui2d};

/// A mesh's streams agree with its positions, its indices are whole triangles of its vertices and its ranges stay
/// inside the indices.
pub fn mesh(m: &Mesh) -> Result<(), Error> {
    let n = match &m.positions {
        Positions::F32(v) => v.len(),
        Positions::Q16 { data, .. } => data.len(),
    };
    let same = |what: &str, k: usize| {
        if k == n {
            Ok(())
        } else {
            Err(Error(format!("mesh {}: {what} {k} for {n} positions", m.name)))
        }
    };
    if let Some(v) = &m.normals {
        same("normals", v.len())?;
    }
    if let Some(v) = &m.uvs {
        same("uvs", v.len())?;
    }
    if let Some(c) = &m.colors {
        same(
            "colors",
            match c {
                Colors::U8(v) => v.len(),
                Colors::F32(v) => v.len(),
            },
        )?;
    }
    for (name, v) in &m.extra {
        same(name, v.len())?;
    }
    let (ni, bad) = match &m.indices {
        Indices::U16(v) => (v.len(), v.iter().any(|&i| usize::from(i) >= n)),
        Indices::U32(v) => (v.len(), v.iter().any(|&i| i as usize >= n)),
    };
    if ni % 3 != 0 || bad {
        return Err(Error(format!("mesh {}: bad indices", m.name)));
    }
    if m.ranges
        .iter()
        .any(|r| u64::from(r.first) + u64::from(r.count) > ni as u64)
    {
        return Err(Error(format!("mesh {}: a range past the indices", m.name)));
    }
    Ok(())
}

/// A texture's texels fit its size: palette bits 4 or 8 and an index image of the right size; BC blocks of the
/// right size.
pub fn texture(t: &Texture) -> Result<(), Error> {
    let (w, h) = (u64::from(t.width), u64::from(t.height));
    match &t.pixels {
        Pixels::Palette { bits, indices, .. } => {
            if *bits != 4 && *bits != 8 {
                return Err(Error(format!("palette bits {bits}")));
            }
            if indices.len() as u64 != (w * u64::from(*bits)).div_ceil(8) * h {
                return Err(Error("palette indices of the wrong size".into()));
            }
        }
        Pixels::Bc { format, blocks } => {
            let block = match format {
                BcFormat::Bc1 | BcFormat::Bc4 => 8,
                BcFormat::Bc7 => 16,
            };
            if blocks.len() as u64 != w.div_ceil(4) * h.div_ceil(4) * block {
                return Err(Error("BC blocks of the wrong size".into()));
            }
        }
        Pixels::Rgba8(_) => {}
    }
    Ok(())
}

/// The road's per-triangle streams have one value per triangle and every triangle's points exist.
pub fn physics(p: &Physics) -> Result<(), Error> {
    let n = p.road_tris.len();
    if p.road_surface.len() != n
        || p.road_flags.len() != n
        || p.road_section.len() != n
        || p.road_tris.iter().flatten().any(|&i| i as usize >= p.road_points.len())
        || (!p.road_shade.is_empty() && p.road_shade.len() != n)
    {
        return Err(Error("physics: road streams disagree".into()));
    }
    Ok(())
}

/// A Ui2d record's references stay inside it: every image and palette index exists, every rectangle lies inside its
/// image, every font's glyphs are sorted by code with no code twice, its kerning sorted by (left, right) with no pair
/// twice, and its `missing` glyph exists.
pub fn ui2d(u: &Ui2d) -> Result<(), Error> {
    let place = |what: &dyn Fn() -> String, image: u32, palette: u16, r: &Rect| -> Result<(), Error> {
        let Some(t) = u.images.get(image as usize) else {
            return Err(Error(format!("ui2d {}: {}: no image {image}", u.id, what())));
        };
        let palettes = match &t.pixels {
            Pixels::Palette { palettes, .. } => palettes.len(),
            _ => 1,
        };
        if usize::from(palette) >= palettes {
            return Err(Error(format!("ui2d {}: {}: no palette {palette}", u.id, what())));
        }
        if u32::from(r.x) + u32::from(r.w) > t.width || u32::from(r.y) + u32::from(r.h) > t.height {
            return Err(Error(format!("ui2d {}: {}: a rectangle past its image", u.id, what())));
        }
        Ok(())
    };
    for p in &u.pieces {
        place(&|| format!("piece {}", p.name), p.image, p.palette, &p.rect)?;
    }
    for d in &u.dials {
        place(&|| format!("dial {}", d.full_scale_rpm), d.image, d.palette, &d.rect)?;
    }
    for f in &u.fonts {
        let bad = |what: &str| Err(Error(format!("ui2d {}: font {}: {what}", u.id, f.name)));
        if f.glyphs.windows(2).any(|w| w[0].code >= w[1].code) {
            return bad("glyphs not sorted by code");
        }
        if f.kerning
            .windows(2)
            .any(|w| (w[0].left, w[0].right) >= (w[1].left, w[1].right))
        {
            return bad("kerning not sorted");
        }
        if f.missing.is_some_and(|m| m as usize >= f.glyphs.len()) {
            return bad("no missing glyph");
        }
        for g in &f.glyphs {
            for i in &g.images {
                place(
                    &|| format!("font {} glyph {:#x}", f.name, g.code),
                    i.image,
                    i.palette,
                    &i.rect,
                )?;
            }
        }
    }
    Ok(())
}

/// A car's color chips are one per paint, and its drawing facts (`Car.draw`) line up with what they describe: the night
/// set's facts exactly when the
/// car has a night set, a LOD law per level, and per set (and its `extra` set) a material, part and mesh entry per
/// material, placed mesh and mesh, a range entry per mesh range whose runs add up to the range's triangles, and
/// every run's state in the table.
pub fn car_draw(c: &Car) -> Result<(), Error> {
    if let Some(s) = &c.paint_swatches
        && s.len() != c.visual.paints.len()
    {
        return Err(Error(format!("car {}: {} color chips for {} paints", c.id, s.len(), c.visual.paints.len())));
    }
    let Some(d) = &c.draw else { return Ok(()) };
    let v = &c.visual;
    let bad = |what: String| Err(Error(format!("car {}: draw facts: {what}", c.id)));
    if d.lods.len() != v.lods.len() {
        return bad(format!("{} LOD laws for {} levels", d.lods.len(), v.lods.len()));
    }
    let states = d.states.len();
    let set = |name: &str, s: &MeshSet, f: &SetFacts| -> Result<(), Error> {
        lined_up(name, s, &f.materials, &f.parts, &f.meshes, states)
            .and_then(|()| {
                lined_up(
                    &format!("{name} extra"),
                    &f.extra,
                    &f.extra_materials,
                    &f.extra_parts,
                    &f.extra_meshes,
                    states,
                )
            })
            .map_err(|e| Error(format!("car {}: draw facts: {}", c.id, e.0)))
    };
    set("body", &v.body, &d.body)?;
    match (&v.night, &d.night) {
        (Some(s), Some(f)) => set("night", s, f)?,
        (None, None) => {}
        _ => return bad("the night set's facts without a night set, or the other way round".into()),
    }
    Ok(())
}

fn lined_up(
    name: &str,
    s: &MeshSet,
    materials: &[MaterialFacts],
    parts: &[PartFacts],
    meshes: &[MeshFacts],
    states: usize,
) -> Result<(), Error> {
    let count = |what: &str, have: usize, want: usize| {
        if have == want {
            Ok(())
        } else {
            Err(Error(format!("{name}: {have} {what} facts for {want}")))
        }
    };
    count("material", materials.len(), s.materials.len())?;
    count("part", parts.len(), s.parts.len())?;
    count("mesh", meshes.len(), s.meshes.len())?;
    for (m, f) in s.meshes.iter().zip(meshes) {
        if f.ranges.len() != m.ranges.len() {
            return Err(Error(format!(
                "{name}: mesh {}: {} range facts for {} ranges",
                m.name,
                f.ranges.len(),
                m.ranges.len()
            )));
        }
        for (k, (r, rf)) in m.ranges.iter().zip(&f.ranges).enumerate() {
            let tris: u64 = rf.runs.iter().map(|x| u64::from(x.triangles)).sum();
            if tris * 3 != u64::from(r.count) {
                return Err(Error(format!(
                    "{name}: mesh {} range {k}: runs of {tris} triangles for {} indices",
                    m.name, r.count
                )));
            }
            if rf.runs.iter().any(|x| x.state as usize >= states) {
                return Err(Error(format!(
                    "{name}: mesh {} range {k}: a state past the table",
                    m.name
                )));
            }
        }
        if let Some(keys) = &f.face_keys {
            let n = match &m.indices {
                Indices::U16(v) => v.len(),
                Indices::U32(v) => v.len(),
            };
            if keys.len() * 3 != n {
                return Err(Error(format!(
                    "{name}: mesh {}: {} face keys for {} triangles",
                    m.name,
                    keys.len(),
                    n / 3
                )));
            }
        }
    }
    Ok(())
}

/// A Gt2Classic record holds exactly one part (the tables, the car rows, the license demos or a course's block); a
/// course's sections each have the 16 cells of their 4x4 grid, every cell entry a face of the section; the car rows
/// are in car ID order (GT2 finds a car by a binary search); a demo has one input per played tick (`ticks - 1`).
pub fn gt2_classic(c: &Gt2Classic) -> Result<(), Error> {
    let parts = [
        c.tables.is_some(),
        c.course.is_some(),
        c.cars.is_some(),
        c.demos.is_some(),
        c.events.is_some(),
    ];
    if parts.iter().filter(|&&p| p).count() != 1 {
        return Err(Error(format!(
            "gt2-classic {}: not exactly one of tables, course, cars, demos and events",
            c.id
        )));
    }
    if let Some(models) = &c.models {
        if c.cars.is_none() {
            return Err(Error(format!("gt2-classic {}: car models without the car rows", c.id)));
        }
        if models.windows(2).any(|w| w[0].car >= w[1].car) {
            return Err(Error(format!("gt2-classic {}: car models not in car code order", c.id)));
        }
    }
    if (c.arcade_parts.is_some() || c.car_colors.is_some()) && c.cars.is_none() {
        return Err(Error(format!("gt2-classic {}: Arcade part rows or car colors without the car rows", c.id)));
    }
    if (c.opponents.is_some() || c.picks.is_some() || c.arcade_courses.is_some()) && c.events.is_none() {
        return Err(Error(format!("gt2-classic {}: opponents, pick tables or Arcade courses without the events", c.id)));
    }
    if let Some(colors) = &c.car_colors
        && colors.iter().any(|k| k.letters.len() != k.swatches.len())
    {
        return Err(Error(format!("gt2-classic {}: a car's letters and swatches differ in count", c.id)));
    }
    for e in c.events.iter().flatten() {
        if e.cars.len() > 16 {
            return Err(Error(format!(
                "gt2-classic {}: event {}: {} cars, more than 16",
                c.id,
                e.event_id,
                e.cars.len()
            )));
        }
    }
    if let Some(course) = &c.course {
        for (i, s) in course.sections.iter().enumerate() {
            if s.grid.cells.len() != 16 {
                return Err(Error(format!(
                    "gt2-classic {}: section {i}: {} grid cells, not 16",
                    c.id,
                    s.grid.cells.len()
                )));
            }
            if s.grid.cells.iter().flatten().any(|&f| f as usize >= s.faces.len()) {
                return Err(Error(format!(
                    "gt2-classic {}: section {i}: a grid cell past its faces",
                    c.id
                )));
            }
        }
    }
    if let Some(cars) = &c.cars
        && cars.cars.windows(2).any(|w| w[0].id >= w[1].id)
    {
        return Err(Error(format!("gt2-classic {}: car rows not in car ID order", c.id)));
    }
    for d in c.demos.iter().flatten() {
        if d.ticks == 0 || d.inputs.len() != d.ticks as usize - 1 {
            return Err(Error(format!(
                "gt2-classic {}: {}: {} inputs for {} ticks",
                c.id,
                d.file,
                d.inputs.len(),
                d.ticks
            )));
        }
    }
    Ok(())
}
