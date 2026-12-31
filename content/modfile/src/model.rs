//! A car as `car.glb` and a track's road as `road.glb`: the writer. Written for the Blender probe (which asks what
//! stock Blender keeps of a file it did not edit); reading a model back into an Edit comes with the geometry step.
//!
//! * A mesh of the record is one glTF mesh, a primitive for each draw range in order, over one set of vertices.
//! * Every vertex carries `_GTL_V`, its number in its mesh plus 1, so a vertex is known again after Blender has
//!   split and reordered them. A triangle over the same three vertices as an earlier one (the two sides of a
//!   wall) gets vertices of its own, with the same numbers, because Blender deletes such a face otherwise.
//! * A node for each placed mesh, named `<name>#<k>`, its matrix from the placement; `extras.gtl` says which.
//! * Positions are the record's own values; no axis is turned (OVol and glTF are both right-handed, +y up).

use std::collections::BTreeSet;

use ovol::models::records::car::{Car, MeshSet};
use ovol::models::records::course::Physics;
use ovol::models::records::material::{Alpha, Blend, Sampler, Wrap};
use ovol::models::records::mesh::{Colors, Indices, Mesh, Positions};
use ovol::models::records::texture::{Pixels, TexRef, TexSet};
use serde_json::{Value, json};

use crate::glb::{self, AlphaMode, Glb, Image, Mode, Node, Prim, Verts};
use crate::texture;

/// The file's name in a car's folder.
pub const CAR_FILE: &str = "car.glb";
/// The driven road's file in a track's folder.
pub const ROAD_FILE: &str = "road.glb";

/// A mesh's positions as floats (a quantized mesh: `offset + scale * q`, in `f32`).
pub(crate) fn positions(m: &Mesh) -> Vec<[f32; 3]> {
    match &m.positions {
        Positions::F32(p) => p.clone(),
        Positions::Q16 { offset, scale, data } => data
            .iter()
            .map(|q| [0, 1, 2].map(|k| offset[k] + scale[k] * f32::from(q[k])))
            .collect(),
    }
}

/// A mesh's indices as `u32`.
pub(crate) fn indices(m: &Mesh) -> Vec<u32> {
    match &m.indices {
        Indices::U16(i) => i.iter().map(|x| u32::from(*x)).collect(),
        Indices::U32(i) => i.clone(),
    }
}

fn blend_word(b: Blend) -> &'static str {
    match b {
        Blend::Alpha => "alpha",
        Blend::Average => "average",
        Blend::Add => "add",
        Blend::Subtract => "subtract",
        Blend::AddQuarter => "add-quarter",
        Blend::Darken => "darken",
        Blend::Premultiplied => "premultiplied",
    }
}

fn wrap_code(w: Wrap) -> u32 {
    match w {
        Wrap::Clamp => 33071,
        Wrap::Repeat => 10497,
        Wrap::Mirror => 33648,
    }
}

/// The picture file of a texture reference (a palette texture: of its group).
fn picture_of(textures: &TexSet, r: TexRef) -> Option<String> {
    let t = textures.textures.get(r.texture as usize)?;
    Some(match t.pixels {
        Pixels::Palette { .. } => texture::file_name(r.texture, Some(r.palette)),
        _ => texture::file_name(r.texture, None),
    })
}

struct Build<'a> {
    glb: Glb,
    textures: &'a TexSet,
}

impl Build<'_> {
    fn image(&mut self, file: &str) -> usize {
        match self.glb.images.iter().position(|i| i.uri.as_deref() == Some(file)) {
            Some(k) => k,
            None => {
                let name = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".png").to_string();
                self.glb.images.push(Image {
                    name,
                    uri: Some(file.to_string()),
                    bytes: None,
                });
                self.glb.images.len() - 1
            }
        }
    }

    /// The set's materials as glTF materials; the first one's index.
    fn materials(&mut self, set: &MeshSet, set_name: &str, variants: &[u32]) -> usize {
        let first = self.glb.materials.len();
        for (k, m) in set.materials.iter().enumerate() {
            let mut g = glb::Material::new(&format!("{k} {}", m.name));
            g.base_color = m.base_color.map(f64::from);
            g.nearest = m.sampler == Sampler::Nearest;
            g.wrap = [wrap_code(m.wrap[0]), wrap_code(m.wrap[1])];
            g.double_sided = m.double_sided;
            if let Some((color, _)) = m.emissive {
                g.emissive = color.map(|c| f64::from(c.clamp(0.0, 1.0)));
            }
            let mut extras = json!({ "set": set_name, "material": k });
            g.alpha = match m.alpha {
                Alpha::Opaque => AlphaMode::Opaque,
                Alpha::Clip { cutoff } => AlphaMode::Mask(f64::from(cutoff)),
                Alpha::Blend { mode, stp } => {
                    extras["blend"] = json!({ "mode": blend_word(mode), "stp": stp });
                    AlphaMode::Blend
                }
            };
            // The picture of each paint; the file shows the first.
            let pick = |variant: u32| match variant {
                0 => m.texture,
                v => m.variants.get(v as usize - 1).copied().or(m.texture),
            };
            let shown = variants.first().copied().unwrap_or(0);
            if let Some(file) = pick(shown).and_then(|r| picture_of(self.textures, r)) {
                g.image = Some(self.image(&file));
            }
            if !m.variants.is_empty() {
                let paints: Vec<Value> = variants
                    .iter()
                    .map(|v| pick(*v).and_then(|r| picture_of(self.textures, r)).map(Value::String).unwrap_or(Value::Null))
                    .collect();
                extras["paints"] = Value::Array(paints);
            }
            g.extras = json!({ "gtl": extras });
            self.glb.materials.push(g);
        }
        first
    }

    /// The set's meshes as glTF meshes: for each, its glTF mesh (None: no face to write).
    fn meshes(&mut self, set: &MeshSet, prefix: &str, first_material: usize) -> Result<Vec<Option<usize>>, String> {
        let mut out = Vec::new();
        for (k, m) in set.meshes.iter().enumerate() {
            let pos = positions(m);
            let idx = indices(m);
            let n = pos.len();
            if n == 0 || n >= (1 << 24) {
                out.push(None);
                continue;
            }
            if idx.iter().any(|i| *i as usize >= n) {
                return Err(format!("mesh {k}: an index past its vertices"));
            }
            // Which file vertex each corner uses: its own, or a copy for a twin triangle.
            let mut from: Vec<u32> = (0..n as u32).collect();
            let mut seen: BTreeSet<[u32; 3]> = BTreeSet::new();
            let mut corners = idx.clone();
            for tri in corners.chunks_exact_mut(3) {
                let mut key = [tri[0], tri[1], tri[2]];
                key.sort_unstable();
                if !seen.insert(key) {
                    for c in tri.iter_mut() {
                        from.push(*c);
                        *c = from.len() as u32 - 1;
                    }
                }
            }
            let take3 = |src: &[[f32; 3]]| -> Vec<f32> { from.iter().flat_map(|v| src[*v as usize]).collect() };
            let mut v = Verts {
                count: from.len(),
                attrs: Vec::new(),
            };
            v.push("POSITION", 3, take3(&pos));
            let sorted = m
                .ranges
                .iter()
                .any(|r| set.materials.get(r.material as usize).is_some_and(|x| x.ps1_sort.is_some()));
            if let Some(nrm) = m.normals.as_ref().filter(|x| x.len() == n) {
                // GT2's sorted faces keep sort points where normals go: not normals, so not under that name.
                v.push(if sorted { "_GTL_SORT" } else { "NORMAL" }, 3, take3(nrm));
            }
            if let Some(uv) = m.uvs.as_ref().filter(|x| x.len() == n) {
                v.push("TEXCOORD_0", 2, from.iter().flat_map(|i| uv[*i as usize]).collect());
            }
            match &m.colors {
                Some(Colors::U8(c)) if c.len() == n => v.attrs.push(glb::Attr {
                    name: "COLOR_0".into(),
                    comps: 4,
                    data: from.iter().flat_map(|i| c[*i as usize].map(|b| f32::from(b) / 255.0)).collect(),
                    bytes: true,
                }),
                Some(Colors::F32(c)) if c.len() == n => {
                    v.push("COLOR_0", 4, from.iter().flat_map(|i| c[*i as usize]).collect());
                }
                _ => {}
            }
            v.push("_GTL_V", 1, from.iter().map(|i| (*i + 1) as f32).collect());
            for (x, (_, stream)) in m.extra.iter().enumerate() {
                if stream.len() == n {
                    v.push(&format!("_GTL_X{x}"), 3, take3(stream));
                }
            }
            self.glb.verts.push(v);
            let verts = self.glb.verts.len() - 1;
            let mut prims = Vec::new();
            for r in &m.ranges {
                let (a, b) = (r.first as usize, (r.first as usize).saturating_add(r.count as usize));
                let Some(tri) = corners.get(a..b).filter(|t| !t.is_empty() && t.len().is_multiple_of(3)) else {
                    continue;
                };
                prims.push(Prim {
                    mode: Mode::Triangles,
                    verts,
                    indices: tri.to_vec(),
                    material: ((r.material as usize) < set.materials.len()).then(|| first_material + r.material as usize),
                });
            }
            if prims.is_empty() {
                self.glb.verts.pop();
                out.push(None);
                continue;
            }
            self.glb.meshes.push(glb::Mesh {
                name: format!("{prefix}{k}"),
                prims,
                extras: Value::Null,
            });
            out.push(Some(self.glb.meshes.len() - 1));
        }
        Ok(out)
    }

    fn node(&mut self, n: Node) -> usize {
        self.glb.nodes.push(n);
        self.glb.nodes.len() - 1
    }
}

fn empty(name: &str, at: [f32; 3], extras: Value) -> Node {
    let mut n = Node::new(name);
    n.matrix[12] = f64::from(at[0]);
    n.matrix[13] = f64::from(at[1]);
    n.matrix[14] = f64::from(at[2]);
    n.extras = json!({ "gtl": extras });
    n
}

/// A car as `car.glb`: the body set (and the night set), a node for each level of detail and placed mesh, and
/// empties for the wheels and lamps. Pictures are named by file, as Export writes them under `textures/`.
pub fn car_glb(car: &Car, textures: &TexSet) -> Result<Glb, String> {
    let mut b = Build {
        glb: Glb {
            extras: json!({ "gtl": { "format": 1, "item": car.id, "kind": "car" } }),
            ..Glb::default()
        },
        textures,
    };
    let variants: Vec<u32> = car.visual.paints.iter().map(|p| p.variant).collect();
    for (set_name, prefix, set) in [("body", "m", Some(&car.visual.body)), ("night", "n", car.visual.night.as_ref())] {
        let Some(set) = set else { continue };
        let first = b.materials(set, set_name, &variants);
        let meshes = b.meshes(set, prefix, first)?;
        let mut root = Node::new(set_name);
        let mut lods: Vec<Node> = car
            .visual
            .lods
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let mut n = Node::new(&format!("{set_name}.lod{k}"));
                n.extras = json!({ "gtl": { "set": set_name, "lod": k, "distance_m": l.distance_m } });
                n
            })
            .collect();
        for (k, part) in set.parts.iter().enumerate() {
            let mut n = Node::new(&format!("{}#{k}", part.name));
            for c in 0..3 {
                for r in 0..3 {
                    n.matrix[c * 4 + r] = f64::from(part.linear[c][r]);
                }
                n.matrix[12 + c] = part.origin[c];
            }
            n.mesh = meshes.get(part.mesh as usize).copied().flatten();
            n.extras = json!({ "gtl": { "set": set_name, "instance": k } });
            let at = b.node(n);
            match part.lod.and_then(|l| lods.get_mut(usize::from(l))) {
                Some(lod) => lod.children.push(at),
                None => root.children.push(at),
            }
        }
        for lod in lods {
            let at = b.node(lod);
            root.children.push(at);
        }
        let at = b.node(root);
        b.glb.roots.push(at);
    }
    for w in &car.visual.wheels {
        let at = b.node(empty(
            &format!("wheel.{}", w.place),
            w.centre,
            json!({ "wheel": w.place, "radius_m": w.radius_m }),
        ));
        b.glb.roots.push(at);
    }
    for (k, l) in car.visual.lights.iter().enumerate() {
        let at = b.node(empty(&format!("lamp.{k}"), l.position, json!({ "lamp": k, "kind": l.kind })));
        b.glb.roots.push(at);
    }
    Ok(b.glb)
}

/// A track's driven road as `road.glb`: the road as one mesh (a primitive for each surface code and flags value
/// in use), the walls as quads 1 m tall, each AI line as a line through its nodes, and an empty for each grid
/// slot. Every road point carries `_GTL_V`, every wall corner `_GTL_W`, every line node `_GTL_V`.
pub fn road_glb(p: &Physics) -> Result<Glb, String> {
    let mut g = Glb {
        extras: json!({ "gtl": { "format": 1, "item": p.id, "kind": "road" } }),
        ..Glb::default()
    };
    let unit = p.unit_m as f32;
    let meters = |raw: &[i32; 3]| -> [f32; 3] { raw.map(|x| x as f32 * unit) };
    let n = p.road_points.len();
    if n > 0 && n < (1 << 24) && !p.road_tris.is_empty() {
        let mut v = Verts {
            count: n,
            attrs: Vec::new(),
        };
        v.push("POSITION", 3, p.road_points.iter().flat_map(meters).collect());
        v.push("_GTL_V", 1, (1..=n).map(|k| k as f32).collect());
        g.verts.push(v);
        // A primitive for each (surface, flags) pair in use, in order.
        let pair = |k: usize| (p.road_surface.get(k).copied().unwrap_or(0), p.road_flags.get(k).copied().unwrap_or(0));
        let pairs: BTreeSet<(u8, u8)> = (0..p.road_tris.len()).map(pair).collect();
        let mut prims = Vec::new();
        for (surface, flags) in pairs {
            let mut name = format!("code-{surface}");
            if flags != 0 {
                name.push_str(&format!(" f{flags:02x}"));
            }
            let mut m = glb::Material::new(&name);
            // A gray for each code, so the surfaces can be told apart.
            let shade = 0.25 + 0.09 * f64::from(surface % 8);
            m.base_color = [shade, shade, shade, 1.0];
            m.extras = json!({ "gtl": { "surface": surface, "flags": flags } });
            g.materials.push(m);
            let mut indices = Vec::new();
            for (k, t) in p.road_tris.iter().enumerate() {
                if pair(k) == (surface, flags) {
                    if t.iter().any(|i| *i as usize >= n) {
                        return Err("the road names a point it does not have".to_string());
                    }
                    indices.extend_from_slice(t);
                }
            }
            prims.push(Prim {
                mode: Mode::Triangles,
                verts: 0,
                indices,
                material: Some(g.materials.len() - 1),
            });
        }
        g.meshes.push(glb::Mesh {
            name: "road".into(),
            prims,
            extras: Value::Null,
        });
        let mut node = Node::new("road");
        node.mesh = Some(g.meshes.len() - 1);
        g.nodes.push(node);
        g.roots.push(g.nodes.len() - 1);
    }
    if !p.walls.is_empty() {
        let mut pos = Vec::new();
        let mut ids = Vec::new();
        let mut indices = Vec::new();
        for (k, w) in p.walls.iter().enumerate() {
            let (a, b) = (meters(&w.a), meters(&w.b));
            let base = (k * 4) as u32;
            for c in [a, b, [b[0], b[1] + 1.0, b[2]], [a[0], a[1] + 1.0, a[2]]] {
                pos.extend_from_slice(&c);
                ids.push((k + 1) as f32);
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        let mut v = Verts {
            count: p.walls.len() * 4,
            attrs: Vec::new(),
        };
        v.push("POSITION", 3, pos);
        v.push("_GTL_W", 1, ids);
        g.verts.push(v);
        let mut m = glb::Material::new("walls");
        m.base_color = [0.8, 0.3, 0.2, 1.0];
        m.double_sided = true;
        g.materials.push(m);
        g.meshes.push(glb::Mesh {
            name: "walls".into(),
            prims: vec![Prim {
                mode: Mode::Triangles,
                verts: g.verts.len() - 1,
                indices,
                material: Some(g.materials.len() - 1),
            }],
            extras: Value::Null,
        });
        let mut node = Node::new("walls");
        node.mesh = Some(g.meshes.len() - 1);
        g.nodes.push(node);
        g.roots.push(g.nodes.len() - 1);
    }
    // A line node has no height of its own: the height of the nearest road point, so it lies on the road.
    let height = |x: f32, z: f32| -> f32 {
        let mut best = (f32::INFINITY, 0.0);
        for q in &p.road_points {
            let m = meters(q);
            let d = (m[0] - x) * (m[0] - x) + (m[2] - z) * (m[2] - z);
            if d < best.0 {
                best = (d, m[1]);
            }
        }
        best.1
    };
    for line in &p.ai_lines {
        if line.nodes.len() < 2 {
            continue;
        }
        let mut v = Verts {
            count: line.nodes.len(),
            attrs: Vec::new(),
        };
        v.push(
            "POSITION",
            3,
            line.nodes
                .iter()
                .flat_map(|n| [n.position_m[0], height(n.position_m[0], n.position_m[1]), n.position_m[1]])
                .collect(),
        );
        v.push("_GTL_V", 1, (1..=line.nodes.len()).map(|k| k as f32).collect());
        g.verts.push(v);
        g.meshes.push(glb::Mesh {
            name: format!("line.{}", line.kind),
            prims: vec![Prim {
                mode: Mode::LineStrip,
                verts: g.verts.len() - 1,
                indices: (0..line.nodes.len() as u32).collect(),
                material: None,
            }],
            extras: Value::Null,
        });
        let mut node = Node::new(&format!("line.{}", line.kind));
        node.mesh = Some(g.meshes.len() - 1);
        node.extras = json!({ "gtl": { "line": line.kind } });
        g.nodes.push(node);
        g.roots.push(g.nodes.len() - 1);
    }
    let grid_unit = p.grid_unit_m as f32;
    let heading = f64::from(p.grid_heading_raw) / 4096.0 * std::f64::consts::TAU;
    for (k, slot) in p.grid.iter().enumerate() {
        g.nodes.push(empty(
            &format!("grid.{k}"),
            slot.map(|x| x as f32 * grid_unit),
            json!({ "grid": k, "heading_rad": heading }),
        ));
        g.roots.push(g.nodes.len() - 1);
    }
    for (k, s) in p.starts.iter().enumerate() {
        g.nodes.push(empty(
            &format!("grid.{k}"),
            s.position_m.map(|x| x as f32),
            json!({ "grid": k, "heading_rad": s.heading_rad }),
        ));
        g.roots.push(g.nodes.len() - 1);
    }
    Ok(g)
}

#[cfg(test)]
mod tests;
