//! The `.glb` reader. It takes what Blender writes back and refuses what would change the meaning of a file.
//! Every count is checked against the bytes that are there before memory is taken, and no index is trusted.

use std::collections::BTreeMap;

use serde_json::Value;

use super::accessor::Reader;
use super::{AlphaMode, Attr, Glb, IDENTITY, Image, MAX_DEPTH, Material, Mesh, Mode, Node, Prim, Verts};

/// The largest JSON part read, bytes.
const MAX_JSON: usize = 64 << 20;

/// [`encode_uri`]'s inverse; None when the result is not text.
fn decode_uri(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            o.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(o).ok()
}

pub(super) const AGAIN: &str = "Export it from Blender again as glTF Binary (.glb).";

pub(super) fn le32(b: &[u8], at: usize) -> Option<usize> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

pub(super) fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

pub(super) fn uint(v: &Value, k: &str) -> Option<usize> {
    v.get(k).and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok())
}

pub(super) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A name for a message: short, with no control characters.
fn shown(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(40).collect()
}

fn numbers<const N: usize>(v: Option<&Value>, default: [f64; N]) -> Result<[f64; N], ()> {
    let Some(v) = v else { return Ok(default) };
    let a = v.as_array().filter(|a| a.len() == N).ok_or(())?;
    let mut out = default;
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64().filter(|x| x.is_finite()).ok_or(())?;
    }
    Ok(out)
}

pub(super) fn node_matrix(n: &Value) -> Result<[f64; 16], ()> {
    if n.get("matrix").is_some() {
        return numbers(n.get("matrix"), IDENTITY);
    }
    let t = numbers(n.get("translation"), [0.0; 3])?;
    let q = numbers(n.get("rotation"), [0.0, 0.0, 0.0, 1.0])?;
    let s = numbers(n.get("scale"), [1.0; 3])?;
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut m = [0.0; 16];
    for c in 0..3 {
        for k in 0..3 {
            m[c * 4 + k] = r[c][k] * s[c];
        }
    }
    m[12] = t[0];
    m[13] = t[1];
    m[14] = t[2];
    m[15] = 1.0;
    Ok(m)
}

/// Extensions that change what the file's own data means: a file that needs one is refused.
const REFUSED: [&str; 6] = [
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_mesh_quantization",
    "KHR_texture_basisu",
    "EXT_texture_webp",
    "KHR_texture_transform",
];

/// Reads a `.glb`. The error is a line for a player: what is wrong and what to do.
pub fn read(b: &[u8]) -> Result<Glb, String> {
    if b.len() < 20 || b.get(0..4) != Some(b"glTF") {
        return Err(format!("not a glTF binary file. {AGAIN}"));
    }
    let early = || format!("not a glTF binary file (it ends early). {AGAIN}");
    if le32(b, 4) != Some(2) {
        return Err(format!("not a glTF 2.0 file. {AGAIN}"));
    }
    if le32(b, 8) != Some(b.len()) {
        return Err(early());
    }
    let (mut json, mut bin): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    let mut p = 12usize;
    while p + 8 <= b.len() {
        let n = le32(b, p).ok_or_else(early)?;
        let ty = b.get(p + 4..p + 8).ok_or_else(early)?;
        let end = (p + 8).checked_add(n).ok_or_else(early)?;
        let body = b.get(p + 8..end).ok_or_else(early)?;
        match ty {
            b"JSON" if json.is_none() => json = Some(body),
            b"BIN\0" if bin.is_none() => bin = Some(body),
            _ => {}
        }
        p = end;
    }
    let json = json.ok_or_else(early)?;
    if json.len() > MAX_JSON {
        return Err(format!("its description is over {} MB. {AGAIN}", MAX_JSON >> 20));
    }
    let j: Value =
        serde_json::from_slice(json)
            .map_err(|_| format!("not a glTF binary file (its description does not read). {AGAIN}"))?;
    if j.pointer("/asset/version").and_then(Value::as_str) != Some("2.0") {
        return Err(format!("not a glTF 2.0 file. {AGAIN}"));
    }
    for e in arr(&j, "extensionsRequired") {
        let e = e.as_str().unwrap_or("");
        if REFUSED.contains(&e) {
            return Err(format!(
                "it is packed in a way this game does not read ({}). \
                 In Blender's export, turn Compression off, then export again.",
                shown(e)
            ));
        }
    }
    for e in arr(&j, "extensionsUsed") {
        if REFUSED.contains(&e.as_str().unwrap_or("")) {
            return Err(format!(
                "it is packed in a way this game does not read ({}). \
                 In Blender's export, turn Compression off, then export again.",
                shown(e.as_str().unwrap_or(""))
            ));
        }
    }
    if arr(&j, "buffers").len() > 1 || arr(&j, "buffers").iter().any(|x| x.get("uri").is_some()) {
        return Err(format!("its data is outside the file. {AGAIN}"));
    }
    let bin = bin.unwrap_or(&[]);
    let mut rd = Reader { j: &j, bin, spent: 0 };
    let mut out = Glb {
        extras: j.pointer("/asset/extras").cloned().unwrap_or(Value::Null),
        ..Glb::default()
    };
    // Images.
    for (k, im) in arr(&j, "images").iter().enumerate() {
        let name = text(im, "name").to_string();
        let what = format!("picture {k}");
        if let Some(uri) = im.get("uri").and_then(Value::as_str) {
            if uri.starts_with("data:") {
                return Err(format!(
                    "{what}: stored as text inside the file. In Blender's export, choose glTF Binary (.glb)."
                ));
            }
            let path = decode_uri(uri).filter(|p| crate::names::name_ok(p).is_ok()).ok_or_else(|| {
                format!(
                    "{what}: its file name leads out of the mod's folder. Keep the pictures in the textures folder."
                )
            })?;
            out.images.push(Image {
                name,
                uri: Some(path),
                bytes: None,
            });
        } else {
            let v = uint(im, "bufferView")
                .and_then(|vi| arr(&j, "bufferViews").get(vi))
                .ok_or_else(|| format!("{what}: the file is damaged. {AGAIN}"))?;
            let (o, l) = (uint(v, "byteOffset").unwrap_or(0), uint(v, "byteLength").unwrap_or(0));
            let bytes = o
                .checked_add(l)
                .and_then(|end| bin.get(o..end))
                .ok_or_else(|| format!("{what}: the file ends early. {AGAIN}"))?;
            rd.spend(bytes.len() / 4, &what)?;
            out.images.push(Image {
                name,
                uri: None,
                bytes: Some(bytes.to_vec()),
            });
        }
    }
    // Materials.
    for m in arr(&j, "materials") {
        let name = text(m, "name").to_string();
        let what = format!("material '{}'", shown(&name));
        let damaged = |_| format!("{what}: the file is damaged. {AGAIN}");
        let pbr = m.get("pbrMetallicRoughness").unwrap_or(&Value::Null);
        let mut mat = Material::new(&name);
        mat.base_color = numbers(pbr.get("baseColorFactor"), [1.0; 4]).map_err(damaged)?;
        mat.emissive = numbers(m.get("emissiveFactor"), [0.0; 3]).map_err(damaged)?;
        if let Some(t) = pbr.get("baseColorTexture") {
            if uint(t, "texCoord").unwrap_or(0) != 0 {
                return Err(format!("{what}: its picture uses a second UV map. Use the first UV map only."));
            }
            let tex = uint(t, "index")
                .and_then(|i| arr(&j, "textures").get(i))
                .ok_or_else(|| damaged(()))?;
            let image = uint(tex, "source").filter(|i| *i < out.images.len()).ok_or_else(|| {
                format!("{what}: its picture is not a PNG file. Use PNG pictures.")
            })?;
            mat.image = Some(image);
            let s = uint(tex, "sampler")
                .and_then(|s| arr(&j, "samplers").get(s))
                .unwrap_or(&Value::Null);
            mat.nearest = uint(s, "magFilter") == Some(9728);
            mat.wrap = [
                uint(s, "wrapS").unwrap_or(10497) as u32,
                uint(s, "wrapT").unwrap_or(10497) as u32,
            ];
        }
        mat.alpha = match m.get("alphaMode").and_then(Value::as_str).unwrap_or("OPAQUE") {
            "MASK" => AlphaMode::Mask(
                m.get("alphaCutoff")
                    .and_then(Value::as_f64)
                    .filter(|c| c.is_finite())
                    .unwrap_or(0.5),
            ),
            "BLEND" => AlphaMode::Blend,
            _ => AlphaMode::Opaque,
        };
        mat.double_sided = m.get("doubleSided").and_then(Value::as_bool).unwrap_or(false);
        mat.extras = m.get("extras").cloned().unwrap_or(Value::Null);
        out.materials.push(mat);
    }
    // Meshes. Primitives that name the same accessors share one vertex set.
    let mut sets: BTreeMap<Vec<(String, usize)>, usize> = BTreeMap::new();
    for (k, g) in arr(&j, "meshes").iter().enumerate() {
        let name = text(g, "name").to_string();
        let mesh_name = if name.is_empty() { format!("mesh {k}") } else { format!("mesh {}", shown(&name)) };
        let mut prims = Vec::new();
        for pr in arr(g, "primitives") {
            let what = mesh_name.as_str();
            if pr.get("extensions").is_some_and(|e| {
                e.as_object().is_some_and(|o| o.keys().any(|k| REFUSED.contains(&k.as_str())))
            }) {
                return Err(format!(
                    "{what}: packed in a way this game does not read. \
                     In Blender's export, turn Compression off, then export again."
                ));
            }
            if !arr(pr, "targets").is_empty() {
                return Err(format!("{what}: it has shape keys. Apply them in Blender, then export again."));
            }
            let mode = uint(pr, "mode").unwrap_or(4);
            if !matches!(mode, 1 | 3..=6) {
                // Points and line loops: nothing of the game's own is stored so; left out, as Blender's stray points
                // are.
                continue;
            }
            let Some(attrs) = pr.get("attributes").and_then(Value::as_object) else {
                return Err(format!("{what}: the file is damaged. {AGAIN}"));
            };
            let mut key: Vec<(String, usize)> = Vec::new();
            for (an, av) in attrs {
                if an.starts_with("JOINTS_") || an.starts_with("WEIGHTS_") {
                    return Err(format!(
                        "{what}: it is bound to bones. Remove the armature in Blender, then export again."
                    ));
                }
                let ai = av
                    .as_u64()
                    .and_then(|x| usize::try_from(x).ok())
                    .ok_or_else(|| format!("{what}: the file is damaged. {AGAIN}"))?;
                key.push((an.clone(), ai));
            }
            key.sort();
            let verts = match sets.get(&key) {
                Some(v) => *v,
                None => {
                    let mut v = Verts::default();
                    let mut count = None;
                    for (an, ai) in &key {
                        let (data, comps, bytes) = rd.floats(*ai, what)?;
                        let n = data.len() / comps;
                        if *count.get_or_insert(n) != n {
                            return Err(format!("{what}: the file is damaged. {AGAIN}"));
                        }
                        if data.iter().any(|x| !x.is_finite()) {
                            return Err(format!(
                                "{what}: a value of {} is not a number. Fix the mesh in Blender, then export again.",
                                shown(an)
                            ));
                        }
                        v.attrs.push(Attr {
                            name: an.clone(),
                            comps,
                            data,
                            bytes,
                        });
                    }
                    v.count = count.unwrap_or(0);
                    if v.attr("POSITION").is_none_or(|p| p.comps != 3) {
                        return Err(format!("{what}: the file is damaged. {AGAIN}"));
                    }
                    out.verts.push(v);
                    sets.insert(key, out.verts.len() - 1);
                    out.verts.len() - 1
                }
            };
            let nv = out.verts[verts].count;
            let idx = match uint(pr, "indices") {
                Some(ia) => rd.indices(ia, what)?,
                None => {
                    rd.spend(nv, what)?;
                    (0..nv as u32).collect()
                }
            };
            if let Some(bad) = idx.iter().find(|i| **i as usize >= nv) {
                return Err(format!(
                    "{what}: a face names vertex {bad} of {nv}. The file is damaged; export again."
                ));
            }
            let (mode, indices) = match mode {
                1 => (Mode::Lines, idx),
                3 => (Mode::LineStrip, idx),
                4 => (Mode::Triangles, idx),
                5 => {
                    rd.spend(idx.len().saturating_mul(3), what)?;
                    let t = (2..idx.len())
                        .flat_map(|i| {
                            if i % 2 == 0 {
                                [idx[i - 2], idx[i - 1], idx[i]]
                            } else {
                                [idx[i - 1], idx[i - 2], idx[i]]
                            }
                        })
                        .collect();
                    (Mode::Triangles, t)
                }
                _ => {
                    rd.spend(idx.len().saturating_mul(3), what)?;
                    (Mode::Triangles, (2..idx.len()).flat_map(|i| [idx[0], idx[i - 1], idx[i]]).collect())
                }
            };
            let whole = match mode {
                Mode::Triangles => indices.len().is_multiple_of(3),
                Mode::Lines => indices.len().is_multiple_of(2),
                Mode::LineStrip => true,
            };
            if !whole {
                return Err(format!("{what}: the file is damaged. {AGAIN}"));
            }
            let material = match uint(pr, "material") {
                Some(m) if m < out.materials.len() => Some(m),
                Some(_) => return Err(format!("{what}: the file is damaged. {AGAIN}")),
                None => None,
            };
            prims.push(Prim {
                mode,
                verts,
                indices,
                material,
            });
        }
        out.meshes.push(Mesh {
            name,
            prims,
            extras: g.get("extras").cloned().unwrap_or(Value::Null),
        });
    }
    // Nodes.
    let jn = arr(&j, "nodes");
    let n = jn.len();
    let mut has_parent = vec![false; n];
    for (i, x) in jn.iter().enumerate() {
        let name = text(x, "name").to_string();
        let what = format!("object '{}'", shown(&name));
        if x.get("skin").is_some() {
            return Err(format!("{what}: it is bound to bones. Remove the armature in Blender, then export again."));
        }
        let matrix = node_matrix(x).map_err(|_| format!("{what}: the file is damaged. {AGAIN}"))?;
        let mesh = match uint(x, "mesh") {
            Some(m) if m < out.meshes.len() => Some(m),
            Some(_) => return Err(format!("{what}: the file is damaged. {AGAIN}")),
            None => None,
        };
        let mut children = Vec::new();
        for c in arr(x, "children") {
            match c.as_u64().and_then(|c| usize::try_from(c).ok()) {
                Some(c) if c < n && c != i && !has_parent[c] => {
                    has_parent[c] = true;
                    children.push(c);
                }
                _ => return Err(format!("{what}: the file is damaged. {AGAIN}")),
            }
        }
        out.nodes.push(Node {
            name,
            matrix,
            mesh,
            children,
            extras: x.get("extras").cloned().unwrap_or(Value::Null),
        });
    }
    let scene = uint(&j, "scene").unwrap_or(0);
    out.roots = match arr(&j, "scenes").get(scene) {
        Some(s) => arr(s, "nodes")
            .iter()
            .filter_map(|v| v.as_u64().and_then(|v| usize::try_from(v).ok()))
            .filter(|r| *r < n && !has_parent[*r])
            .collect(),
        None => (0..n).filter(|i| !has_parent[*i]).collect(),
    };
    // No cycles and no tree deeper than the cap (children each have one parent, so a walk from the roots ends).
    let mut depth_of = vec![usize::MAX; n];
    let mut stack: Vec<(usize, usize)> = out.roots.iter().map(|r| (*r, 0)).collect();
    while let Some((i, d)) = stack.pop() {
        if d > MAX_DEPTH {
            return Err(format!(
                "objects are nested more than {MAX_DEPTH} deep. Flatten them in Blender, then export again."
            ));
        }
        if depth_of[i] != usize::MAX {
            return Err(format!("the file is damaged. {AGAIN}"));
        }
        depth_of[i] = d;
        for c in &out.nodes[i].children {
            stack.push((*c, d + 1));
        }
    }
    Ok(out)
}
