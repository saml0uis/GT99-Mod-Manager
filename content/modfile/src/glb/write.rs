//! The `.glb` writer. The same [`Glb`] gives the same bytes.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::{AlphaMode, Glb, IDENTITY, Mode};

struct Out {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Out {
    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
            "target": target,
        }));
        self.bin.extend_from_slice(bytes);
        self.views.len() - 1
    }
}

const TYPES: [&str; 4] = ["SCALAR", "VEC2", "VEC3", "VEC4"];

impl Glb {
    /// The file's bytes. An error names what cannot be written (a vertex set with no vertices, attributes of
    /// different lengths, an index past its vertices).
    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut out = Out {
            bin: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
        };
        // Vertex sets: an accessor for each attribute.
        let mut sets: Vec<Vec<(String, usize)>> = Vec::new();
        for (k, v) in self.verts.iter().enumerate() {
            if v.count == 0 {
                return Err(format!("vertex set {k} has no vertices"));
            }
            let mut names = Vec::new();
            for a in &v.attrs {
                if !(1..=4).contains(&a.comps) || a.data.len() != v.count * a.comps {
                    return Err(format!("vertex set {k}: {} does not hold {} vertices", a.name, v.count));
                }
                let bytes: Vec<u8> = if a.bytes {
                    a.data.iter().map(|x| (x * 255.0).round().clamp(0.0, 255.0) as u8).collect()
                } else {
                    a.data.iter().flat_map(|x| x.to_le_bytes()).collect()
                };
                let view = out.view(&bytes, 34962);
                let mut acc = json!({
                    "bufferView": view,
                    "componentType": if a.bytes { 5121 } else { 5126 },
                    "count": v.count,
                    "type": TYPES[a.comps - 1],
                });
                if a.bytes {
                    acc["normalized"] = json!(true);
                }
                if a.name == "POSITION" {
                    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                    for p in a.data.chunks_exact(a.comps) {
                        for (c, x) in p.iter().take(3).enumerate() {
                            lo[c] = lo[c].min(*x);
                            hi[c] = hi[c].max(*x);
                        }
                    }
                    if lo.iter().chain(&hi).any(|x| !x.is_finite()) {
                        return Err(format!("vertex set {k}: a position is not a number"));
                    }
                    acc["min"] = json!(lo);
                    acc["max"] = json!(hi);
                }
                out.accessors.push(acc);
                names.push((a.name.clone(), out.accessors.len() - 1));
            }
            if !names.iter().any(|n| n.0 == "POSITION") {
                return Err(format!("vertex set {k} has no POSITION"));
            }
            sets.push(names);
        }
        let mut meshes = Vec::new();
        for m in &self.meshes {
            let mut prims = Vec::new();
            for p in &m.prims {
                let Some(v) = self.verts.get(p.verts) else {
                    return Err(format!("mesh {}: no vertex set {}", m.name, p.verts));
                };
                if let Some(bad) = p.indices.iter().find(|i| **i as usize >= v.count) {
                    return Err(format!("mesh {}: index {bad} past its {} vertices", m.name, v.count));
                }
                let whole = match p.mode {
                    Mode::Triangles => p.indices.len().is_multiple_of(3),
                    Mode::Lines => p.indices.len().is_multiple_of(2),
                    Mode::LineStrip => p.indices.len() >= 2,
                };
                if !whole || p.indices.is_empty() {
                    return Err(format!("mesh {}: {} indices do not make whole faces", m.name, p.indices.len()));
                }
                let (bytes, ct): (Vec<u8>, u32) = if v.count <= 65_535 {
                    (p.indices.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect(), 5123)
                } else {
                    (p.indices.iter().flat_map(|i| i.to_le_bytes()).collect(), 5125)
                };
                let view = out.view(&bytes, 34963);
                out.accessors.push(json!({
                    "bufferView": view,
                    "componentType": ct,
                    "count": p.indices.len(),
                    "type": "SCALAR",
                }));
                let mut attrs = Map::new();
                for (name, acc) in &sets[p.verts] {
                    attrs.insert(name.clone(), json!(acc));
                }
                let mut prim = json!({
                    "attributes": attrs,
                    "indices": out.accessors.len() - 1,
                    "mode": match p.mode { Mode::Triangles => 4, Mode::Lines => 1, Mode::LineStrip => 3 },
                });
                if let Some(mat) = p.material {
                    if mat >= self.materials.len() {
                        return Err(format!("mesh {}: no material {mat}", m.name));
                    }
                    prim["material"] = json!(mat);
                }
                prims.push(prim);
            }
            if prims.is_empty() {
                return Err(format!("mesh {} has no faces", m.name));
            }
            let mut mesh = json!({ "name": m.name, "primitives": prims });
            if !m.extras.is_null() {
                mesh["extras"] = m.extras.clone();
            }
            meshes.push(mesh);
        }
        // Materials, with a texture and a sampler for each (picture, filter, wrap) in use.
        let mut textures: Vec<Value> = Vec::new();
        let mut samplers: Vec<Value> = Vec::new();
        let mut tex_of: BTreeMap<(usize, bool, [u32; 2]), usize> = BTreeMap::new();
        let mut materials = Vec::new();
        for m in &self.materials {
            let mut pbr = json!({
                "baseColorFactor": m.base_color,
                "metallicFactor": 0.0,
                "roughnessFactor": 1.0,
            });
            if let Some(image) = m.image {
                if image >= self.images.len() {
                    return Err(format!("material {}: no image {image}", m.name));
                }
                let key = (image, m.nearest, m.wrap);
                let n = textures.len();
                let t = *tex_of.entry(key).or_insert_with(|| {
                    let filter = if m.nearest { 9728 } else { 9729 };
                    samplers.push(json!({
                        "magFilter": filter,
                        "minFilter": filter,
                        "wrapS": m.wrap[0],
                        "wrapT": m.wrap[1],
                    }));
                    textures.push(json!({ "source": image, "sampler": samplers.len() - 1 }));
                    n
                });
                pbr["baseColorTexture"] = json!({ "index": t });
            }
            let mut mat = json!({
                "name": m.name,
                "pbrMetallicRoughness": pbr,
                "doubleSided": m.double_sided,
                "emissiveFactor": m.emissive,
            });
            match m.alpha {
                AlphaMode::Opaque => {}
                AlphaMode::Mask(c) => {
                    mat["alphaMode"] = json!("MASK");
                    mat["alphaCutoff"] = json!(c);
                }
                AlphaMode::Blend => mat["alphaMode"] = json!("BLEND"),
            }
            if !m.extras.is_null() {
                mat["extras"] = m.extras.clone();
            }
            materials.push(mat);
        }
        let mut images = Vec::new();
        for i in &self.images {
            let mut im = json!({ "name": i.name });
            match (&i.uri, &i.bytes) {
                (Some(uri), _) => im["uri"] = json!(encode_uri(uri)),
                (None, Some(bytes)) => {
                    let view = out.view(bytes, 0);
                    // An image's view has no target.
                    if let Some(o) = out.views[view].as_object_mut() {
                        o.remove("target");
                    }
                    im["bufferView"] = json!(view);
                    im["mimeType"] = json!("image/png");
                }
                (None, None) => return Err(format!("image {} has no file and no bytes", i.name)),
            }
            images.push(im);
        }
        let mut nodes = Vec::new();
        for n in &self.nodes {
            let mut node = json!({ "name": n.name });
            if n.matrix != IDENTITY {
                if n.matrix.iter().any(|x| !x.is_finite()) {
                    return Err(format!("node {}: its matrix is not numbers", n.name));
                }
                node["matrix"] = json!(n.matrix);
            }
            if let Some(m) = n.mesh {
                if m >= self.meshes.len() {
                    return Err(format!("node {}: no mesh {m}", n.name));
                }
                node["mesh"] = json!(m);
            }
            if !n.children.is_empty() {
                if n.children.iter().any(|c| *c >= self.nodes.len()) {
                    return Err(format!("node {}: a child that is not there", n.name));
                }
                node["children"] = json!(n.children);
            }
            if !n.extras.is_null() {
                node["extras"] = n.extras.clone();
            }
            nodes.push(node);
        }
        let mut asset = json!({ "version": "2.0", "generator": "GT Legacy" });
        if !self.extras.is_null() {
            asset["extras"] = self.extras.clone();
        }
        let mut doc = Map::new();
        doc.insert("asset".into(), asset);
        doc.insert("scene".into(), json!(0));
        doc.insert("scenes".into(), json!([{ "nodes": self.roots }]));
        let mut put = |k: &str, v: Vec<Value>| {
            if !v.is_empty() {
                doc.insert(k.to_string(), Value::Array(v));
            }
        };
        put("nodes", nodes);
        put("meshes", meshes);
        put("materials", materials);
        put("textures", textures);
        put("samplers", samplers);
        put("images", images);
        put("accessors", out.accessors);
        put("bufferViews", out.views);
        while !out.bin.len().is_multiple_of(4) {
            out.bin.push(0);
        }
        if !out.bin.is_empty() {
            doc.insert("buffers".into(), json!([{ "byteLength": out.bin.len() }]));
        }
        let mut js = serde_json::to_vec(&Value::Object(doc)).map_err(|e| e.to_string())?;
        while !js.len().is_multiple_of(4) {
            js.push(b' ');
        }
        let total = 12 + 8 + js.len() + if out.bin.is_empty() { 0 } else { 8 + out.bin.len() };
        let total32 = u32::try_from(total).map_err(|_| "the file would be over 4 GB".to_string())?;
        let mut b = Vec::with_capacity(total);
        b.extend_from_slice(b"glTF");
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&total32.to_le_bytes());
        b.extend_from_slice(&(js.len() as u32).to_le_bytes());
        b.extend_from_slice(b"JSON");
        b.extend_from_slice(&js);
        if !out.bin.is_empty() {
            b.extend_from_slice(&(out.bin.len() as u32).to_le_bytes());
            b.extend_from_slice(b"BIN\0");
            b.extend_from_slice(&out.bin);
        }
        Ok(b)
    }
}

/// A file name as a URI: the few letters a URI cannot hold, as `%XX`.
fn encode_uri(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_' | b'~' | b'(' | b')' | b'\'') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}
