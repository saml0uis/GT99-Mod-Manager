use super::*;
use ovol::models::records::car::PaintLighting;

/// A car with two paints over the texture module's test set (groups 0 and 2), chips and lit tables.
pub(crate) fn car() -> (Car, TexSet) {
    let (set, tex) = crate::texture::tests::set();
    let mut car = crate::specs::tests::car();
    car.id = "gt2-test".into();
    car.visual.body = set;
    car.visual.paints = vec![
        Paint {
            name: "Bayside Blue".into(),
            code: "TV2".into(),
            variant: 0,
        },
        Paint {
            name: "White #2".into(),
            code: String::new(),
            variant: 1,
        },
    ];
    car.paint_swatches = Some(vec![[0x1c, 0x3f, 0xa0], [0xf0, 0xf0, 0xf0]]);
    let lit = |d: f32| LitMaterial {
        diffuse: [d, 0.25, 0.63, 1.0],
        shininess: 48.0,
        ..LitMaterial::default()
    };
    car.paint_lighting = Some(PaintLighting {
        body: vec![vec![lit(0.11), lit(0.2)], vec![lit(0.9), lit(0.8)]],
        night: Vec::new(),
    });
    (car, tex)
}

fn read(car: &Car, tex: &TexSet, text: &str) -> (Vec<PaintOp>, Vec<u32>, Vec<String>) {
    let mut f = Faults::default();
    let (ops, removed) = diff(car, tex, text, FILE, &mut f);
    (ops, removed, f.0.into_iter().map(|x| x.text).collect())
}

#[test]
fn an_export_read_back_is_no_change() {
    let (car, tex) = car();
    let t = export(&car, &tex);
    assert!(t.starts_with("gtl-paints 1 gt2-test\n"), "{t}");
    assert!(t.contains("# paint 0: painted in textures/t00.p00.png; lit table 0\npaint.0.name = Bayside Blue\npaint.0.code = TV2\npaint.0.chip = 1c3fa0\n"), "{t}");
    assert!(t.contains("# paint 1: painted in textures/t00.p02.png; lit table 0\npaint.1.name = White #2\npaint.1.code = \n"), "{t}");
    assert!(t.contains("\npalette.0.3 = 2800ffff 2810efff "), "{t}");
    assert!(t.contains("\nlit.1.0.diffuse = 0.9 0.25 0.63 1\nlit.1.0.specular = 0 0 0 0\nlit.1.0.emission = 0 0 0 0\nlit.1.0.shininess = 48\n"), "{t}");
    assert_eq!(read(&car, &tex, &t), (Vec::new(), Vec::new(), Vec::new()));
}

#[test]
fn each_changed_line_is_exactly_that_change() {
    let (car, tex) = car();
    let t = export(&car, &tex);
    let cases: Vec<(&str, &str, PaintOp)> = vec![
        ("paint.0.name = Bayside Blue", "paint.0.name = Sunset # Orange", PaintOp::Name { paint: 0, name: "Sunset # Orange".into() }),
        ("paint.1.code = ", "paint.1.code = QM1", PaintOp::Code { paint: 1, code: "QM1".into() }),
        ("paint.1.chip = f0f0f0", "paint.1.chip = ff7a1a  # orange", PaintOp::Chip { paint: 1, rgb: [0xff, 0x7a, 0x1a] }),
        (
            "lit.0.1.diffuse = 0.2 0.25 0.63 1",
            "lit.0.1.diffuse = 0.1 0.2 0.3 1",
            PaintOp::Lit { night: false, table: 0, material: 1, term: Term::Diffuse, value: vec![0.1, 0.2, 0.3, 1.0] },
        ),
        (
            "lit.1.1.shininess = 48",
            "lit.1.1.shininess = 12.5",
            PaintOp::Lit { night: false, table: 1, material: 1, term: Term::Shininess, value: vec![12.5] },
        ),
    ];
    for (from, to, want) in cases {
        assert!(t.contains(&format!("{from}\n")), "{from}");
        let changed = t.replacen(&format!("{from}\n"), &format!("{to}\n"), 1);
        let (ops, removed, faults) = read(&car, &tex, &changed);
        assert_eq!((ops.as_slice(), removed, faults), ([want].as_slice(), Vec::new(), Vec::new()), "{to}");
        let (mut c, mut x) = (car.clone(), tex.clone());
        apply(&mut c, &mut x, &ops).unwrap();
        // The changed car exports as the changed file (comments aside) and reads back as no change.
        let after = export(&c, &x);
        assert_eq!(after.lines().zip(t.lines()).filter(|(a, b)| a != b).count(), 1, "{to}");
        assert_eq!(read(&c, &x, &changed), (Vec::new(), Vec::new(), Vec::new()), "{to}");
    }
    // A palette line: one color changed, written short (rrggbb).
    let line = t.lines().find(|l| l.starts_with("palette.0.1 = ")).unwrap();
    let mut colors: Vec<&str> = line["palette.0.1 = ".len()..].split(' ').collect();
    colors[5] = "123456";
    let changed = t.replace(line, &format!("palette.0.1 = {}", colors.join(" ")));
    let (ops, _, faults) = read(&car, &tex, &changed);
    assert_eq!(faults, Vec::<String>::new());
    let (mut c, mut x) = (car.clone(), tex.clone());
    apply(&mut c, &mut x, &ops).unwrap();
    let Pixels::Palette { palettes, .. } = &x.textures[0].pixels else { panic!() };
    assert_eq!(palettes[1][5], [0x12, 0x34, 0x56, 0xff]);
    assert_eq!(palettes[1][4], [20, 64, 191, 255]);
    assert_eq!(read(&c, &x, &export(&c, &x)), (Vec::new(), Vec::new(), Vec::new()));
}

#[test]
fn a_new_paint_is_a_copy_with_palettes_of_its_own() {
    let (car, tex) = car();
    let t = export(&car, &tex) + "paint.2.from = 1\npaint.2.name = Sunset Orange\npaint.2.chip = ff7a1a\n";
    let (ops, removed, faults) = read(&car, &tex, &t);
    assert_eq!(faults, Vec::<String>::new());
    assert_eq!(removed, Vec::<u32>::new());
    assert_eq!(
        ops,
        [
            PaintOp::Add { from: 1 },
            PaintOp::Name { paint: 2, name: "Sunset Orange".into() },
            PaintOp::Chip { paint: 2, rgb: [0xff, 0x7a, 0x1a] }
        ]
    );
    let (mut c, mut x) = (car.clone(), tex.clone());
    apply(&mut c, &mut x, &ops).unwrap();
    assert_eq!(c.visual.paints.len(), 3);
    assert_eq!((c.visual.paints[2].variant, c.visual.paints[2].code.as_str()), (3, ""));
    // Its group is a copy of paint 1's two palettes (bands 0 and 1), at the texture's end.
    assert_eq!(c.visual.body.materials[0].variants, [TexRef { texture: 0, palette: 2 }, TexRef { texture: 0, palette: 0 }, TexRef { texture: 0, palette: 4 }]);
    let Pixels::Palette { palettes, .. } = &x.textures[0].pixels else { panic!() };
    assert_eq!((palettes.len(), &palettes[4], &palettes[5]), (6, &palettes[2], &palettes[3]));
    assert_eq!(c.paint_swatches.as_ref().unwrap()[2], [0xff, 0x7a, 0x1a]);
    let l = c.paint_lighting.as_ref().unwrap();
    // The table no paint reads is kept; the new paint's is a copy of the one paint 1 reads.
    assert_eq!((l.body.len(), &l.body[1], &l.body[2]), (3, &car.paint_lighting.as_ref().unwrap().body[1], &l.body[0]));
    // The old paints draw as before: their records are untouched but for the list that grew.
    assert_eq!(c.visual.body.materials[0].texture, car.visual.body.materials[0].texture);
    let after = export(&c, &x);
    assert!(after.contains("# paint 2: painted in textures/t00.p04.png; lit table 2\npaint.2.name = Sunset Orange\n"), "{after}");
    assert_eq!(read(&c, &x, &after), (Vec::new(), Vec::new(), Vec::new()));
    // The file the player wrote reads against the base as the same three changes each time.
    assert_eq!(read(&car, &tex, &t).0, ops);
}

#[test]
fn a_removed_paint_and_what_is_refused() {
    let (car, tex) = car();
    let t = export(&car, &tex);
    let without: String = t.lines().filter(|l| !l.starts_with("paint.0.")).map(|l| format!("{l}\n")).collect();
    let (ops, removed, faults) = read(&car, &tex, &without);
    assert_eq!((ops, removed.clone(), faults), (Vec::new(), vec![0], Vec::new()));
    let mut c = car.clone();
    remove(&mut c, &removed).unwrap();
    assert_eq!(c.visual.paints.len(), 1);
    assert_eq!(c.visual.paints[0].name, "White #2");
    assert_eq!(c.paint_swatches, Some(vec![[0xf0, 0xf0, 0xf0]]));
    assert!(remove(&mut c, &[0]).is_err(), "the last paint stays");
    let one = |text: &str| {
        let (_, _, f) = read(&car, &tex, text);
        assert_eq!(f.len(), 1, "{f:?}");
        f[0].clone()
    };
    let none: String = t.lines().filter(|l| !l.starts_with("paint.")).map(|l| format!("{l}\n")).collect();
    assert_eq!(one(&none), "no paint is left. A car keeps at least one paint.");
    assert!(one(&format!("{t}paint.2.from = 40\n")).contains("paint 2 is copied from paint 40, which is not there."));
    assert!(one(&format!("{t}paint.5.from = 0\n")).contains("a new paint takes the next number, 2."));
    assert!(one(&t.replace("paint.0.code = TV2\n", "")).contains("paint.0.code is missing."));
    assert!(one(&t.replace("paint.1.chip = f0f0f0", "paint.1.chip = orange")).contains("is not a color"));
    assert!(one(&t.replace("lit.0.0.shininess = 48", "lit.0.0.shininess = 500")).contains("1 number from 0 to 128 wanted."));
    assert!(one(&t.replace("lit.0.0.diffuse = 0.11 0.25 0.63 1", "lit.0.0.diffuse = 0.11 nan 0.63 1")).contains("4 numbers from 0 to 16"));
    assert!(one(&t.replace("palette.0.0 = 0a00ffff", "palette.0.0 = zz00ffff")).contains("not rrggbb"));
    assert!(one(&t.replace("palette.0.0 = 0a00ffff ", "palette.0.0 = ")).contains("15 colors, the palette holds 16."));
    assert!(one(&format!("{t}palette.9.9 = 000000\n")).contains("no such line 'palette.9.9'."));
    assert!(one(&format!("{t}hello\n")).contains("not 'name = value'"));
    assert!(one(&t.replace("gtl-paints 1 gt2-test", "gtl-paints 1 gt2-other")).contains("not the paints file"));
    // Changes that do not fit a car are refused at apply too (a stored edit is not trusted either).
    let (mut c, mut x) = (car.clone(), tex.clone());
    for bad in [
        PaintOp::Add { from: 9 },
        PaintOp::Name { paint: 9, name: "x".into() },
        PaintOp::Chip { paint: 9, rgb: [0; 3] },
        PaintOp::Palette { texture: 0, palette: 99, colors: vec![[0; 4]; 16] },
        PaintOp::Palette { texture: 0, palette: 0, colors: vec![[0; 4]; 3] },
        PaintOp::Lit { night: true, table: 0, material: 0, term: Term::Diffuse, value: vec![0.0; 4] },
        PaintOp::Lit { night: false, table: 0, material: 0, term: Term::Diffuse, value: vec![0.0; 2] },
        PaintOp::Lit { night: false, table: 0, material: 0, term: Term::Shininess, value: vec![f32::NAN] },
    ] {
        assert!(apply(&mut c, &mut x, std::slice::from_ref(&bad)).is_err(), "{bad:?}");
    }
    assert_eq!((c, x), (car, tex), "a refused change leaves the car as it was");
}
