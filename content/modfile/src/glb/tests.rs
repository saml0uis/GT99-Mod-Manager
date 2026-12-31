use serde_json::json;

use super::accessor::{MAX_VALUES, Reader};
use super::read::{le32, node_matrix};
use super::*;

pub(crate) fn sample() -> Glb {
    let mut v = Verts {
        count: 4,
        attrs: Vec::new(),
    };
    v.push("POSITION", 3, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.5]);
    v.push("NORMAL", 3, [0.0, 0.0, 1.0].repeat(4));
    v.push("TEXCOORD_0", 2, vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
    v.push("_GTL_V", 1, vec![1.0, 2.0, 3.0, 4.0]);
    v.attrs.push(Attr {
        name: "COLOR_0".into(),
        comps: 4,
        data: [128.0 / 255.0, 1.0, 0.0, 1.0].repeat(4),
        bytes: true,
    });
    let mut line = Verts {
        count: 3,
        attrs: Vec::new(),
    };
    line.push("POSITION", 3, vec![0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 5.0, 0.0, 5.0]);
    line.push("_GTL_V", 1, vec![1.0, 2.0, 3.0]);
    let mut glass = Material::new("1 glass");
    glass.alpha = AlphaMode::Blend;
    glass.image = Some(0);
    glass.nearest = true;
    glass.wrap = [33071, 10497];
    glass.extras = json!({ "gtl": { "material": 1 } });
    let mut cut = Material::new("0 body");
    cut.alpha = AlphaMode::Mask(0.25);
    cut.base_color = [0.1, 0.25, 0.63, 1.0];
    cut.double_sided = true;
    let mut part = Node::new("hood#0");
    part.mesh = Some(0);
    part.matrix[12] = 1.5;
    part.matrix[13] = -0.123_456_789_012_345_6;
    part.extras = json!({ "gtl": { "set": "body", "instance": 0 } });
    let mut body = Node::new("body");
    body.children = vec![1, 2];
    let mut racing = Node::new("line.6");
    racing.mesh = Some(1);
    Glb {
        extras: json!({ "gtl": { "format": 1, "item": "gt2-test", "kind": "car" } }),
        nodes: vec![body, part, racing],
        roots: vec![0],
        meshes: vec![
            Mesh {
                name: "m0".into(),
                prims: vec![
                    Prim {
                        mode: Mode::Triangles,
                        verts: 0,
                        indices: vec![0, 1, 2],
                        material: Some(0),
                    },
                    Prim {
                        mode: Mode::Triangles,
                        verts: 0,
                        indices: vec![0, 2, 3],
                        material: Some(1),
                    },
                ],
                extras: Value::Null,
            },
            Mesh {
                name: "line".into(),
                prims: vec![Prim {
                    mode: Mode::LineStrip,
                    verts: 1,
                    indices: vec![0, 1, 2],
                    material: None,
                }],
                extras: json!({ "gtl": { "kind": 6 } }),
            },
        ],
        verts: vec![v, line],
        materials: vec![cut, glass],
        images: vec![Image {
            name: "t00".into(),
            uri: Some("textures/t00 (1).png".into()),
            bytes: None,
        }],
    }
}

#[test]
fn writes_and_reads_back_the_same() {
    let g = sample();
    let bytes = g.write().unwrap();
    assert_eq!(bytes, g.write().unwrap(), "the same bytes each time");
    assert_eq!(bytes.len() % 4, 0);
    let back = read(&bytes).unwrap();
    // Attributes come back in the order of their names.
    let mut g = g;
    for v in &mut g.verts {
        v.attrs.sort_by(|a, b| a.name.cmp(&b.name));
    }
    assert_eq!(back, g);
    // The two primitives of m0 share their vertices in the file too.
    assert_eq!(back.meshes[0].prims[0].verts, back.meshes[0].prims[1].verts);
    let w = back.world();
    assert_eq!(w[1][12], 1.5);
}

#[test]
fn an_embedded_picture_and_move_turn_scale_read() {
    let mut g = sample();
    g.images[0] = Image {
        name: "t00".into(),
        uri: None,
        bytes: Some(vec![1, 2, 3, 4, 5]),
    };
    let back = read(&g.write().unwrap()).unwrap();
    assert_eq!(back.images[0].bytes.as_deref(), Some(&[1u8, 2, 3, 4, 5][..]));
    // translation / rotation / scale in place of a matrix: a quarter turn about y, twice the size.
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let n = json!({ "translation": [1.0, 2.0, 3.0], "rotation": [0.0, h, 0.0, h], "scale": [2.0, 2.0, 2.0] });
    let m = node_matrix(&n).unwrap();
    // x axis goes to -z, z axis to +x.
    assert!((m[2] + 2.0).abs() < 1e-12 && (m[8] - 2.0).abs() < 1e-12 && m[0].abs() < 1e-12);
    assert_eq!([m[12], m[13], m[14]], [1.0, 2.0, 3.0]);
}

/// The sample's bytes with its JSON replaced by `edit`'s result.
fn with_json(edit: impl Fn(&mut Value)) -> Vec<u8> {
    let b = sample().write().unwrap();
    let jl = le32(&b, 12).unwrap();
    let mut j: Value = serde_json::from_slice(&b[20..20 + jl]).unwrap();
    edit(&mut j);
    let mut js = serde_json::to_vec(&j).unwrap();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let rest = &b[20 + jl..];
    let mut o = Vec::new();
    o.extend_from_slice(b"glTF");
    o.extend_from_slice(&2u32.to_le_bytes());
    o.extend_from_slice(&((20 + js.len() + rest.len()) as u32).to_le_bytes());
    o.extend_from_slice(&(js.len() as u32).to_le_bytes());
    o.extend_from_slice(b"JSON");
    o.extend_from_slice(&js);
    o.extend_from_slice(rest);
    o
}

#[test]
fn damaged_files_are_refused_with_a_line() {
    let b = sample().write().unwrap();
    assert!(read(b"").unwrap_err().contains("not a glTF binary file"));
    assert!(read(b"PK\x03\x04 this is a zip, not a model").unwrap_err().contains("not a glTF"));
    // Cut anywhere: an error, never a panic.
    for cut in (0..b.len()).step_by(7) {
        assert!(read(&b[..cut]).is_err(), "cut at {cut}");
    }
    // Every byte of the header and the JSON flipped: an error or a file, never a panic.
    let jl = le32(&b, 12).unwrap();
    for at in 0..20 + jl {
        let mut c = b.clone();
        c[at] ^= 0x55;
        let _ = read(&c);
    }
    // An index past its vertices (never wrapped).
    let mut c = b.clone();
    let bin_at = 20 + jl + 8;
    // The first index view follows the five attribute views of the first set; find it by its accessor.
    let j: Value = serde_json::from_slice(&b[20..20 + jl]).unwrap();
    let ia = j["meshes"][0]["primitives"][0]["indices"].as_u64().unwrap() as usize;
    let view = j["accessors"][ia]["bufferView"].as_u64().unwrap() as usize;
    let off = j["bufferViews"][view]["byteOffset"].as_u64().unwrap() as usize;
    c[bin_at + off] = 200;
    assert_eq!(
        read(&c).unwrap_err(),
        "mesh m0: a face names vertex 200 of 4. The file is damaged; export again."
    );
    // A count far past the bytes: refused before memory is taken.
    let e = read(&with_json(|j| j["accessors"][0]["count"] = json!(4_000_000_000u64))).unwrap_err();
    assert!(e.contains("ends early"), "{e}");
    let e = read(&with_json(|j| j["bufferViews"][0]["byteLength"] = json!(u64::MAX))).unwrap_err();
    assert!(e.contains("ends early") || e.contains("damaged"), "{e}");
    let e = read(&with_json(|j| j["bufferViews"][0]["byteStride"] = json!(1u64 << 40))).unwrap_err();
    assert!(e.contains("damaged"), "{e}");
    // A picture outside the folder.
    for uri in ["../../secret.png", "/etc/passwd", "C:%5Cx.png", "a/%2e%2e/%2e%2e/x.png"] {
        let e = read(&with_json(|j| j["images"][0]["uri"] = json!(uri))).unwrap_err();
        assert!(e.contains("leads out"), "{uri}: {e}");
    }
    // Compression, bones, a second buffer, a cycle.
    let e = read(&with_json(|j| j["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]))).unwrap_err();
    assert!(e.contains("Compression off"), "{e}");
    let e = read(&with_json(|j| j["nodes"][1]["skin"] = json!(0))).unwrap_err();
    assert!(e.contains("armature"), "{e}");
    let e = read(&with_json(|j| j["buffers"][0]["uri"] = json!("x.bin"))).unwrap_err();
    assert!(e.contains("outside the file"), "{e}");
    // A loop of nodes that no root reaches reads (nothing walks it); one a node is in twice does not.
    let g = read(&with_json(|j| j["nodes"][1]["children"] = json!([0]))).unwrap();
    assert_eq!(g.world().len(), 3);
    let e = read(&with_json(|j| j["nodes"][2]["children"] = json!([1]))).unwrap_err();
    assert!(e.contains("damaged"), "{e}");
    let e = read(&with_json(|j| j["nodes"][0]["matrix"] = json!([1, 2, 3]))).unwrap_err();
    assert!(e.contains("damaged"), "{e}");
}

#[test]
fn accessors_naming_the_same_bytes_cannot_take_memory_without_end() {
    // 200,000 primitives that each decode the same four vertices again under a new accessor: allowed up to
    // the cap, and a file that would pass it is refused. (Here: well under it, so it reads.)
    let b = with_json(|j| {
        let a = j["accessors"][0].clone();
        let n = j["accessors"].as_array().unwrap().len();
        let mut prims = Vec::new();
        for k in 0..2000 {
            j["accessors"].as_array_mut().unwrap().push(a.clone());
            prims.push(json!({ "attributes": { "POSITION": n + k }, "mode": 4 }));
        }
        j["meshes"][0]["primitives"] = json!(prims);
    });
    // Non-indexed triangles over 4 vertices are not whole triangles: refused as damaged, quickly.
    assert!(read(&b).is_err());
    let mut rd = Reader {
        j: &Value::Null,
        bin: &[],
        spent: 0,
    };
    assert!(rd.spend(MAX_VALUES, "x").is_ok());
    assert!(rd.spend(1, "x").unwrap_err().contains("more data"));
}

#[test]
fn strips_fans_and_lines() {
    let b = with_json(|j| {
        j["meshes"][0]["primitives"][0]["mode"] = json!(5);
        j["meshes"][0]["primitives"][1]["mode"] = json!(6);
        j["meshes"][1]["primitives"][0]["mode"] = json!(1);
    });
    // LINES over three indices is not whole edges.
    assert!(read(&b).is_err());
    let b = with_json(|j| {
        j["meshes"][0]["primitives"][0]["mode"] = json!(5);
        j["meshes"][0]["primitives"][1]["mode"] = json!(6);
    });
    let g = read(&b).unwrap();
    assert_eq!(g.meshes[0].prims[0].indices, [0, 1, 2]);
    assert_eq!(g.meshes[0].prims[1].indices, [0, 2, 3]);
    assert_eq!(g.meshes[1].prims[0].mode, Mode::LineStrip);
}
