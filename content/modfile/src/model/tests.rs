use super::*;
use ovol::models::records::car::Wheel;
use ovol::models::records::course::{AiLine, AiNode, Wall};
use ovol::models::records::mesh::DrawRange;
use ovol::models::records::model::{Instance, LodSwitch, Placement};

#[test]
fn a_car_writes_and_reads_back() {
    let (mut car, tex) = crate::paints::tests::car();
    // A wall drawn from both sides: the second triangle is the first one turned round.
    let mesh = &mut car.visual.body.meshes[0];
    mesh.indices = Indices::U16(vec![0, 1, 2, 2, 1, 0, 4, 5, 6, 4, 6, 7]);
    mesh.ranges[0] = DrawRange {
        first: 0,
        count: 6,
        material: 0,
        band: 0,
    };
    mesh.positions = Positions::Q16 {
        offset: [-1.0, 0.0, -2.0],
        scale: [0.001, 0.002, 0.003],
        data: (0..8u16).map(|k| [k * 100, k * 200, k * 300]).collect(),
    };
    mesh.colors = Some(Colors::U8((0..8u8).map(|k| [k, 128, 255, 255]).collect()));
    car.visual.lods = vec![LodSwitch {
        distance_m: Some(30.0),
        rule: 0,
        raw: 0,
    }];
    let part = |lod: Option<u8>, x: f64| Instance {
        name: "body".into(),
        mesh: 0,
        origin: [x, 0.25, 0.0],
        linear: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        variant: 0,
        tint: [1.0; 4],
        flags: 0,
        layer: 0,
        placement: Placement::World,
        lod,
        extras: String::new(),
    };
    car.visual.body.parts = vec![part(Some(0), 0.0), part(None, 1.5)];
    car.visual.wheels = vec![Wheel {
        place: 2,
        centre: [0.7, 0.3, 1.2],
        radius_m: Some(0.31),
        parts: Vec::new(),
    }];
    let g = car_glb(&car, &tex).unwrap();
    let bytes = g.write().unwrap();
    assert_eq!(bytes, car_glb(&car, &tex).unwrap().write().unwrap(), "the same bytes each time");
    let back = glb::read(&bytes).unwrap();
    assert_eq!(back.extras["gtl"]["item"], "gt2-test");
    // The twin triangle got three vertices of its own, with the numbers of the ones it shares.
    let v = &back.verts[0];
    assert_eq!(v.count, 11);
    let ids = &v.attr("_GTL_V").unwrap().data;
    assert_eq!(&ids[8..], [3.0, 2.0, 1.0]);
    assert_eq!(back.meshes[0].prims[0].indices, [0, 1, 2, 8, 9, 10]);
    // Positions are the record's values; colors come back as the bytes they were.
    let pos = &v.attr("POSITION").unwrap().data;
    assert_eq!(&pos[3..6], [-1.0 + 0.001 * 100.0, 0.002 * 200.0, -2.0 + 0.003 * 300.0]);
    let col = v.attr("COLOR_0").unwrap();
    assert!(col.bytes);
    assert_eq!((col.data[4] * 255.0).round(), 1.0);
    // The material shows paint 0's picture and lists each paint's.
    let m = &back.materials[0];
    assert_eq!(m.name, "0 body");
    assert_eq!(back.images[m.image.unwrap()].uri.as_deref(), Some("textures/t00.p00.png"));
    assert_eq!(m.extras["gtl"]["paints"], json!(["textures/t00.p00.png", "textures/t00.p02.png"]));
    // Nodes: body with its level and a part outside any level, and the wheel.
    let names: Vec<&str> = back.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["body#0", "body#1", "body.lod0", "body", "wheel.2"]);
    assert_eq!(back.nodes[3].children, [1, 2]);
    assert_eq!(back.nodes[1].matrix[12], 1.5);
    assert_eq!(back.nodes[0].extras["gtl"]["instance"], 0);
    assert_eq!(back.nodes[4].extras["gtl"]["radius_m"].as_f64().map(|x| x as f32), Some(0.31));
    assert_eq!(back.roots, [3, 4]);
}

#[test]
fn a_road_writes_and_reads_back() {
    let node = |x: f32, z: f32| AiNode {
        arc: false,
        position_m: [x, z],
        radius_m: 0.0,
        raw: Vec::new(),
    };
    let p = Physics {
        id: "gt2-test".into(),
        length_m: 100.0,
        length_raw: 0,
        unit_m: 0.001,
        road_points: vec![[0, 500, 0], [10_000, 500, 0], [10_000, 700, 10_000], [0, 700, 10_000]],
        road_tris: vec![[0, 1, 2], [0, 2, 3]],
        road_surface: vec![0, 3],
        road_flags: vec![0, 4],
        road_section: vec![0, 0],
        walls: vec![Wall {
            a: [0, 500, 0],
            b: [0, 700, 10_000],
            normal: [-10_000, 0],
            section: 0,
        }],
        sections: Vec::new(),
        timing: Vec::new(),
        grid: vec![[100, 50, 200]],
        starts: Vec::new(),
        grid_unit_m: 0.01,
        grid_heading_raw: 1024,
        ai_lines: vec![AiLine {
            kind: 6,
            nodes: vec![node(1.0, 1.0), node(5.0, 5.0), node(9.0, 9.5)],
        }],
        surfaces: None,
        route_marks: None,
        pit_lines: None,
        ai_file: None,
        sector_sets: Vec::new(),
        road_shade: Vec::new(),
        snow: false,
    };
    let back = glb::read(&road_glb(&p).unwrap().write().unwrap()).unwrap();
    let names: Vec<&str> = back.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["road", "walls", "line.6", "grid.0"]);
    assert_eq!(back.materials.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["code-0", "code-3 f04", "walls"]);
    assert_eq!(back.meshes[0].prims.len(), 2);
    assert_eq!(back.meshes[0].prims[0].verts, back.meshes[0].prims[1].verts, "the road's points are shared");
    let line = &back.meshes[2].prims[0];
    assert_eq!((line.mode, line.indices.as_slice()), (Mode::LineStrip, &[0u32, 1, 2][..]));
    // The line lies on the road: the height of the nearest point.
    assert_eq!(back.verts[line.verts].attr("POSITION").unwrap().data[1], 0.5);
    assert_eq!(back.verts[1].attr("_GTL_W").unwrap().data, [1.0; 4]);
    assert_eq!(back.nodes[3].matrix[12..15], [1.0, 0.5, 2.0]);
}
