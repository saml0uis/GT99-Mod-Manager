use super::*;
use ovol::models::records::car::{CarFacts, CarKind, Description, MeshSet, Visual};
use ovol::models::records::gt2_rows::{DbCar, DbEngine, DbGear, DbTireSize, DbTiresFront, DbTiresRear};
use ovol::models::records::spec::{CarSpec, Layout};

pub(crate) fn car() -> Car {
    let mut spec = CarSpec::default();
    spec.body.mass_kg = Some(1560.0);
    spec.body.front_weight = Some(0.55);
    spec.body.track_m = [Some(1.48), None];
    spec.engine.torque_curve = Some(vec![[1000.0, 210.8], [2000.0, 274.6], [3000.0, 333.4]]);
    spec.engine.rev_limit_rpm = Some(8000.0);
    spec.gearbox.ratios = Some(vec![3.827, 2.36, 1.685, 1.312, 1.0, 0.793]);
    spec.gearbox.final_drive = Some(3.545);
    spec.drivetrain.layout = Some(Layout::Awd);
    spec.tires[0].size.width_m = Some(0.245);
    spec.surface_grip = Some([1.0, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3]);
    Car {
        id: "gt4-test".into(),
        description: Description {
            names: vec![("en-US".into(), "Skyline GT-R #1 (R34) '00".into()), ("ja".into(), "スカイライン".into())],
            year: Some(2000),
            price: Some(55_980),
            maker: Some("nissan".into()),
            kind: Some(CarKind::Road),
            label: Some("stock".into()),
            ..Description::default()
        },
        spec,
        rows: Vec::new(),
        tuning: None,
        engine_sound: None,
        visual: Visual {
            lods: Vec::new(),
            body: MeshSet::default(),
            paints: Vec::new(),
            wheels: Vec::new(),
            lights: Vec::new(),
            night: None,
            placement: None,
        },
        paint_lighting: None,
        draw: None,
        facts: Some(CarFacts {
            gear_count: Some(6),
            ..CarFacts::default()
        }),
        paint_swatches: None,
    }
}

fn edits(car: &Car, text: &str) -> (Vec<FieldEdit>, Vec<String>) {
    let mut f = Faults::default();
    let e = diff(car, text, FILE, &mut f);
    (e, f.0.into_iter().map(|x| x.text).collect())
}

#[test]
fn an_export_read_back_is_no_edit() {
    let c = car();
    let t = export(&c);
    assert!(t.starts_with("gtl-specs 1 gt4-test\nname.en-US = Skyline GT-R #1 (R34) '00\n"), "{t}");
    assert!(t.contains("\ncar.spec.body.mass_kg = 1560 "), "{t}");
    assert!(t.contains("# kg, 300..5000\n"), "{t}");
    assert!(t.contains("\ncar.spec.engine.torque_curve = 1000:210.8 2000:274.6 3000:333.4 "), "{t}");
    assert!(t.contains("\ncar.spec.drivetrain.layout = awd "), "{t}");
    assert!(t.contains("# fr ff awd mr rr\n"), "{t}");
    assert!(t.contains("\ncar.spec.body.track_m.0 = 1.48 "), "{t}");
    assert!(t.contains("\n# car.spec.body.track_m.1 ="), "{t}");
    assert!(t.contains("\n# car.spec.aero.cd ="), "{t}");
    assert!(t.contains("\ncar.spec.surface_grip = 1 0.9 0.8 0.7 0.6 0.5 0.4 0.3\n"), "{t}");
    assert!(!t.contains("surface_grip.0"), "{t}");
    assert!(!t.contains("label"), "{t}");
    assert_eq!(edits(&c, &t), (Vec::new(), Vec::new()));
    // Comments, spaces and blank lines are the player's to change.
    let loose = t.replace("# kg, 300..5000", "# my note").replace(" = ", "=").replace('\n', "\n\n");
    assert_eq!(edits(&c, &loose), (Vec::new(), Vec::new()));
}

#[test]
fn each_changed_line_is_exactly_that_edit() {
    let c = car();
    let t = export(&c);
    let fresh = record_lines(&c, true);
    let mut tried = 0;
    for o in fresh.iter().filter(|o| o.value.is_some()) {
        let leaf = leaf_of(&o.name);
        let old = o.value.clone().unwrap();
        let (new, want) = match leaf {
            None => ("Renamed # car".to_string(), Value::Text("Renamed # car".into())),
            Some(Leaf::Text) => ("toyota".to_string(), Value::Text("toyota".into())),
            Some(Leaf::Enum(names)) => {
                let n = names.iter().find(|n| **n != old).unwrap();
                (n.to_string(), Value::Text(n.to_string()))
            }
            Some(Leaf::Int) => {
                let n = old.parse::<i64>().unwrap() + 1;
                (n.to_string(), Value::Int(n))
            }
            Some(Leaf::Number) => {
                let lim = limit(&o.name);
                let x = old.parse::<f64>().unwrap();
                let n = if lim.is_some_and(|l| x + 0.01 > l.1) { x - 0.01 } else { x + 0.01 };
                (text::number(n), Value::Number(text::number(n).parse().unwrap()))
            }
            Some(Leaf::List) if o.name.ends_with("torque_curve") => (
                "1000:200 2500:250.5".to_string(),
                Value::List(vec![
                    Value::List(vec![Value::Number(1000.0), Value::Number(200.0)]),
                    Value::List(vec![Value::Number(2500.0), Value::Number(250.5)]),
                ]),
            ),
            Some(Leaf::List) => ("3.5 2.25".to_string(), Value::List(vec![Value::Number(3.5), Value::Number(2.25)])),
            Some(Leaf::Bool) => unreachable!(),
        };
        let line = format!("{} = {old}", o.name);
        assert!(t.contains(&line), "{line}");
        let changed = t.replacen(&line, &format!("{} = {new}", o.name), 1);
        let (e, faults) = edits(&c, &changed);
        if o.name == "car.spec.surface_grip" {
            assert_eq!(faults.len(), 1, "8 numbers wanted: {faults:?}");
            continue;
        }
        assert_eq!(faults, Vec::<String>::new(), "{}", o.name);
        assert_eq!(
            e,
            [FieldEdit {
                path: o.name.clone(),
                value: want.clone()
            }],
            "{}",
            o.name
        );
        // Applied: that field reads the new value, and a fresh export differs in that one line only.
        let mut d = c.clone();
        apply(&mut d, &e).unwrap();
        let after = export(&d);
        let differ: Vec<(&str, &str)> = t.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(differ.len(), 1, "{}: {differ:?}", o.name);
        assert_eq!(edits(&d, &after), (Vec::new(), Vec::new()));
        assert_eq!(edits(&d, &changed), (Vec::new(), Vec::new()), "{}", o.name);
        tried += 1;
    }
    assert!(tried >= 14, "{tried}");
}

#[test]
fn a_commented_field_can_be_set_and_a_language_added() {
    let c = car();
    let t = export(&c)
        .replace("# car.spec.aero.cd =", "car.spec.aero.cd = 0.31")
        .replace("# car.spec.body.track_m.1 =", "car.spec.body.track_m.1 = 1.49")
        + "name.fr-FR = Skyline\nshort_name.en-US = R34\n";
    let (e, faults) = edits(&c, &t);
    assert_eq!(faults, Vec::<String>::new());
    assert_eq!(e.len(), 4);
    let mut d = c.clone();
    apply(&mut d, &e).unwrap();
    assert_eq!(d.spec.aero.cd, Some(0.31));
    assert_eq!(d.spec.body.track_m, [Some(1.48), Some(1.49)]);
    assert_eq!(d.description.names.len(), 3);
    assert_eq!(d.description.short_names, Some(vec![("en-US".to_string(), "R34".to_string())]));
    // It stays set: the new export has the lines, and reading it back is no edit.
    assert_eq!(edits(&d, &export(&d)), (Vec::new(), Vec::new()));
}

/// A car whose own torque is over the limit (GT4's tank car) is exported, and another line of it changed is
/// that edit with no fault; its curve changed and still over the limit is refused.
#[test]
fn a_cars_own_curve_over_the_limit_is_no_fault_until_it_is_changed() {
    let mut c = car();
    c.spec.engine.torque_curve = Some(vec![[1000.0, 1478.82], [2000.0, 1978.62], [3000.0, 2107.0]]);
    let t = export(&c);
    assert!(t.contains("car.spec.engine.torque_curve = 1000:1478.82 2000:1978.62 3000:2107"), "{t}");
    assert_eq!(edits(&c, &t), (Vec::new(), Vec::new()));
    let (e, f) = edits(&c, &t.replacen("car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 1500", 1));
    assert_eq!((e.len(), e[0].path.as_str(), f), (1, "car.spec.body.mass_kg", Vec::new()));
    let mut d = c.clone();
    assert_eq!(apply(&mut d, &e), Ok(()));
    assert!(d.spec.engine.torque_curve == c.spec.engine.torque_curve && d.spec.body.mass_kg == Some(1500.0));
    let (_, f) = edits(&c, &t.replacen("3000:2107", "3000:2000", 1));
    assert!(f.len() == 1 && f[0].contains("at most 1311 N.m"), "{f:?}");
    let (e, f) = edits(&c, &t.replacen("1000:1478.82 2000:1978.62 3000:2107", "1000:900 2000:1300 3000:1200", 1));
    assert_eq!((e.len(), f), (1, Vec::new()));
}

#[test]
fn bad_lines_are_faults_with_their_line() {
    let c = car();
    let t = export(&c);
    let one = |from: &str, to: &str| {
        assert!(t.contains(from), "{from}");
        let (e, f) = edits(&c, &t.replacen(from, to, 1));
        assert!(e.is_empty() || !f.is_empty());
        assert_eq!(f.len(), 1, "{f:?}");
        f[0].clone()
    };
    let no = t.lines().position(|l| l.starts_with("car.spec.body.mass_kg")).unwrap() + 1;
    assert_eq!(
        one("car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 90"),
        format!("line {no}: car.spec.body.mass_kg = 90 is under 300 (kg).")
    );
    assert!(one("car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 9000").contains("is over 5000 (kg)."));
    assert!(one("car.spec.body.mass_kg = 1560", "car.spec.body.mas_kg = 1560\ncar.spec.body.mass_kg = 1560")
        .contains("no such field 'car.spec.body.mas_kg'."));
    assert!(one("car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 12oo").contains("'12oo' is not a number."));
    assert!(one("car.spec.drivetrain.layout = awd", "car.spec.drivetrain.layout = AWD")
        .contains("'AWD' is not one of fr ff awd mr rr."));
    assert!(one("1000:210.8 2000:274.6 3000:333.4", "1000:210.8")
        .contains("torque curve needs rpm:N.m, 2 to 16 points, rpm rising, at most 1311 N.m."));
    // (over what GT2's conversion of a point holds: it would push the car backward)
    assert!(one("1000:210.8 2000:274.6 3000:333.4", "1000:210.8 2000:1400").contains("at most 1311 N.m"));
    assert!(one("car.spec.body.track_m.0 = 1.48", "car.spec.body.track_m.0 = 0").contains("is under 0.5 (m)."));
    // One item of a list with rules is not a line: it would get past the rules, and grow the list.
    for item in ["car.spec.gearbox.ratios.0 = 0", "car.spec.gearbox.ratios.40 = 3", "car.spec.engine.torque_curve.1.0 = 0"] {
        let said = one("car.description.year = 2000", &format!("car.description.year = 2000\n{item}"));
        assert!(said.contains("write the whole list on the line car.spec."), "{said}");
    }
    // More points or gears than a race uses are taken and said.
    let long: Vec<String> = (1..=17).map(|k| format!("{}:200", k * 400)).collect();
    for (from, to, want) in [
        ("1000:210.8 2000:274.6 3000:333.4", long.join(" "), "only the first 16 points are used in a race; this line has 17."),
        ("3.827 2.36 1.685 1.312 1 0.793", "3.8 2.4 1.7 1.3 1 0.8 0.7 0.6".to_string(), "only the first 7 gears are used in a race; this line has 8."),
    ] {
        let mut f = Faults::default();
        let e = diff(&c, &t.replacen(from, &to, 1), FILE, &mut f);
        assert_eq!((e.len(), f.errors(), f.0.len()), (1, 0, 1), "{f:?}");
        assert!(f.0[0].text.contains(want), "{}", f.0[0].text);
    }
    assert!(one("1000:210.8 2000:274.6 3000:333.4", "2000:210.8 1000:274.6").contains("rpm rising"));
    assert!(one("1000:210.8 2000:274.6 3000:333.4", "1000:210.8 2000:274.6 2000:274.6").ends_with("torque curve: two points have 2000 rpm. Take the repeated point out."));
    assert!(one("1000:210.8 2000:274.6 3000:333.4", "1000 2000").contains("rpm rising"));
    assert!(one("3.827 2.36 1.685 1.312 1 0.793", "3.8 2 1 1 1 1 1 1 1").contains("1 to 7 gears"));
    assert!(one("3.827 2.36 1.685 1.312 1 0.793", "30").contains("1 to 7 gears"));
    assert!(one("car.description.year = 2000", "car.description.year = 3000").contains("is over 2100."));
    assert!(one("car.description.year = 2000", "car.description.year = 2000.5").contains("not a whole number"));
    // A removed line (E26), a line twice, a stray line, another car's file, a path that is not a line's.
    assert_eq!(
        one("car.spec.gearbox.final_drive = 3.545", "# car.spec.gearbox.final_drive = 3.545"),
        "car.spec.gearbox.final_drive is missing. A value cannot be removed; put the line back."
    );
    assert!(one("car.description.year = 2000", "car.description.year = 2000\ncar.description.year = 2001")
        .contains("set twice"));
    assert!(one("car.description.year = 2000", "car.description.year = 2000\nhello there").contains("not 'field = value'"));
    assert!(one("gtl-specs 1 gt4-test", "gtl-specs 1 gt4-other").contains("not the specs file of gt4-test"));
    for bad in [
        "car.visual.lods = 1",
        "car.id = x",
        "car.description.label = x",
        "car.description.names.0.1 = x",
        "car.spec.gearbox.ratios.4000 = 1",
        "car.spec.engine.turbo.stages.4000.rpm = 1",
        "physics.length_m = 1",
        "name. = x",
        "name.../../x = y",
    ] {
        let (_, f) = edits(&c, &format!("{t}{bad}\n"));
        assert_eq!(f.len(), 1, "{bad}: {f:?}");
    }
    // A hostile file: nothing but faults, and no panic.
    let (_, f) = edits(&c, &format!("gtl-specs 1 gt4-test\n{}", "car.spec.body.mass_kg = \u{0}\n".repeat(300)));
    assert!(f.len() >= 300);
}

#[test]
fn a_typed_tenth_sets_and_reads_back() {
    let c = car();
    let t = export(&c).replace("car.spec.body.front_weight = 0.55", "car.spec.body.front_weight = 0.6");
    let (e, f) = edits(&c, &t);
    assert_eq!(f, Vec::<String>::new());
    let mut d = c.clone();
    apply(&mut d, &e).unwrap();
    assert_eq!(d.spec.body.front_weight, Some(0.6));
}

fn db() -> CarRows {
    let mut db = CarRows::default();
    // Two cars that share an engine row, a gear row and (through tires rows of their own) one tire size row,
    // which the first car's rear tires use too.
    db.engine.push(DbEngine {
        rev_limit: 80,
        torque3: 2890,
        ..DbEngine::default()
    });
    db.gear.push(DbGear::default());
    db.gear.push(DbGear::default());
    db.tire_size.push(DbTireSize {
        rim: 16,
        width: 22,
        profile: 10,
        unread_03: 0,
    });
    for _ in 0..2 {
        db.tires_front.push(DbTiresFront::default());
        db.tires_rear.push(DbTiresRear::default());
    }
    for table in [
        db.brake.len(),
        db.brake_controller.len(),
        db.steer.len(),
        db.chassis.len(),
        db.drivetrain.len(),
        db.suspension.len(),
        db.lsd.len(),
    ] {
        assert_eq!(table, 0);
    }
    db.brake.push(Default::default());
    db.brake_controller.push(Default::default());
    db.steer.push(Default::default());
    db.chassis.push(Default::default());
    db.drivetrain.push(Default::default());
    db.suspension.push(Default::default());
    db.lsd.push(Default::default());
    db.cars.push(DbCar {
        id: 1,
        part_gear: 0,
        part_tires_front: 0,
        part_tires_rear: 0,
        ..DbCar::default()
    });
    db.cars.push(DbCar {
        id: 2,
        part_gear: 1,
        part_tires_front: 1,
        part_tires_rear: 1,
        ..DbCar::default()
    });
    db
}

fn gt2_car() -> Car {
    let mut c = car();
    c.id = "gt2-test".into();
    c
}

#[test]
fn gt2_rows_round_trip_and_edit() {
    let c = gt2_car();
    let db = db();
    let slots = gt2_slots(&db, 0).unwrap();
    let t = rows_export(&c, &slots);
    assert!(t.starts_with("gtl-specs 1 gt2-test rows\nname.en-US = "), "{t}");
    assert!(t.contains("\nengine.rev_limit = 80 "), "{t}");
    assert!(t.contains("one step is 100 rpm (8000 rpm), 0..255"), "{t}");
    assert!(t.contains("one step is 0.098 N.m (283.22 N.m), 0..13374"), "{t}");
    assert!(t.contains("\ngear.n_gears = 0 ") && t.contains("forward gear count, 1..7"), "{t}");
    assert!(t.contains("\ncar.description.year = 2000 "), "{t}");
    for hidden in ["owner", "str_", "sound_set", "unread", "car.spec", "tires_front", "engine.price ="] {
        assert!(!t.contains(hidden), "{hidden} in {t}");
    }
    let mut f = Faults::default();
    assert_eq!(rows_diff(&c, &slots, &t, FILE, &mut f), (Vec::new(), Vec::new()));
    assert_eq!(f, Faults::default());
    let changed = t
        .replace("engine.rev_limit = 80 ", "engine.rev_limit = 85 ")
        .replace("car.description.year = 2000", "car.description.year = 2001");
    let (fields, rows) = rows_diff(&c, &slots, &changed, FILE, &mut f);
    assert_eq!(f, Faults::default());
    assert_eq!(fields.len(), 1);
    assert_eq!(
        rows,
        [RowEdit {
            slot: "engine".into(),
            field: "rev_limit".into(),
            value: 85
        }]
    );
    // The engine row is shared by both cars: the edit goes to a copy, the other car keeps its own.
    let mut d = db.clone();
    gt2_apply(&mut d, 0, &rows).unwrap();
    assert_eq!((d.engine.len(), d.cars[0].part_engine, d.cars[1].part_engine), (2, 1, 0));
    assert_eq!((d.engine[0].rev_limit, d.engine[1].rev_limit), (80, 85));
    assert_eq!(d.engine[1].torque3, 2890);
    // The gear row is this car's alone: changed in place.
    let gear = [RowEdit {
        slot: "gear".into(),
        field: "final_default".into(),
        value: 4100,
    }];
    gt2_apply(&mut d, 0, &gear).unwrap();
    assert_eq!((d.gear.len(), d.gear[0].final_default, d.gear[1].final_default), (2, 4100, 0));
    // Faults: out of range, not a number, a removed line, plumbing.
    for (from, to, want) in [
        ("engine.rev_limit = 80 ", "engine.rev_limit = 300 ", "engine.rev_limit = 300 is over 255."),
        ("engine.rev_limit = 80 ", "engine.rev_limit = -1 ", "is under 0."),
        // values of the type's range that no race can load
        ("gear.n_gears = 0 ", "gear.n_gears = 9 ", "gear.n_gears = 9 is over 7."),
        ("engine.torque3 = 2890 ", "engine.torque3 = 14000 ", "engine.torque3 = 14000 is over 13374."),
        ("engine.n_points = 0 ", "engine.n_points = 17 ", "is over 16."),
        ("gear.n_gears = 0 ", "gear.n_gears = 1 ", "gear.n_gears brings gear.ratio1 = 0 into use: set it inside 200..8000."),
        // values the race reads as signed numbers: past these they turn negative there
        ("chassis.mass = 0 ", "chassis.mass = 9000 ", "chassis.mass = 9000 is over 5000."),
        ("chassis.mass = 0 ", "chassis.mass = 299 ", "chassis.mass = 299 is under 300."),
        ("gear.ratio1 = 0 ", "gear.ratio1 = 40000 ", "gear.ratio1 = 40000 is over 8000."),
        ("gear.final_default = 0 ", "gear.final_default = 40000 ", "gear.final_default = 40000 is over 8000."),
        ("chassis.wheelbase = 0 ", "chassis.wheelbase = 8000 ", "chassis.wheelbase = 8000 is over 6500."),
        ("chassis.height = 0 ", "chassis.height = 7000 ", "chassis.height = 7000 is over 6500."),
        ("chassis.front_weight = 0 ", "chassis.front_weight = 150 ", "chassis.front_weight = 150 is over 80."),
        ("engine.rev_limit = 80 ", "engine.rev_limit = fast ", "engine.rev_limit: 'fast' is not a whole number."),
        ("engine.rev_limit = 80 ", "# engine.rev_limit = 80 ", "engine.rev_limit is missing."),
        ("engine.rev_limit = 80 ", "engine.rev_limit = 80 \nengine.owner = 5 ", "no such field 'engine.owner'."),
    ] {
        let mut f = Faults::default();
        rows_diff(&c, &slots, &t.replace(from, to), FILE, &mut f);
        assert_eq!(f.0.len(), 1, "{to}: {f:?}");
        assert!(f.0[0].text.contains(want), "{}", f.0[0].text);
    }
    assert!(gt2_apply(&mut d, 0, &[RowEdit { slot: "engine".into(), field: "owner".into(), value: 1 }]).is_err());
    assert!(gt2_apply(&mut d, 0, &[RowEdit { slot: "engine".into(), field: "rev_limit".into(), value: 999 }]).is_err());
    assert!(gt2_apply(&mut d, 9, &rows).is_err());
}

/// A GT2 car's `rows` identity is its values: this hash is pinned, so a reworded comment, a new limit or
/// another way to print a number cannot make every earlier mod "another version" of its car.
#[test]
fn gt2_identity_is_the_values_not_the_text() {
    let db = db();
    let id = rows_identity(&gt2_slots(&db, 0).unwrap());
    assert!(id.starts_with("brake.") && id.contains("\nengine.rev_limit=80\n") && !id.contains('#') && !id.contains(' '), "{id}");
    assert_eq!(crate::sha_hex(id.as_bytes()), "7d3633aa878876bba99c38ad1fa224b3600446fb141ed6bf3f0dbaf3ac3eaf17");
    let mut other = db.clone();
    other.suspension[0].set("bound_f_lo_max", 9).unwrap();
    assert_ne!(rows_identity(&gt2_slots(&other, 0).unwrap()), id);
    // plumbing is no part of it
    other = db.clone();
    other.engine[0].set("owner", 7).unwrap();
    assert_eq!(rows_identity(&gt2_slots(&other, 0).unwrap()), id);
}

/// An adjustable box takes its gears from the top speed setting: a changed ratio on one is said to do
/// nothing, and switching the setting off brings the car's own ratios into use, filler among them.
#[test]
fn gears_of_an_adjustable_box() {
    let c = gt2_car();
    let mut db = db();
    for (field, v) in [("adjustable", 1), ("auto_level", 5), ("n_gears", 5), ("ratio1", 3000), ("ratio2", 2000), ("ratio3", 65535), ("final_default", 4000)] {
        db.gear[0].set(field, v).unwrap();
    }
    let slots = gt2_slots(&db, 0).unwrap();
    let t = rows_export(&c, &slots);
    let read = |text: String| {
        let mut f = Faults::default();
        let rows = rows_diff(&c, &slots, &text, FILE, &mut f).1;
        (rows.len(), f.0.iter().map(|x| format!("{:?}: {}", x.level, x.text)).collect::<Vec<_>>())
    };
    let (n, said) = read(t.replace("gear.ratio1 = 3000 ", "gear.ratio1 = 3100 ").replace("gear.final_default = 4000 ", "gear.final_default = 4100 "));
    assert_eq!(n, 2);
    assert!(said.len() == 2 && said.iter().all(|s| s.starts_with("Warning") && s.contains("set from the top speed setting") && s.contains("Set gear.adjustable to 0")), "{said:?}");
    assert!(said[0].contains("gear.ratio1") && said[1].contains("gear.final_default"), "{said:?}");
    // with the setting off the ratios are the car's own: no warning, and the filler ones are named
    let (_, said) = read(t.replace("gear.adjustable = 1 ", "gear.adjustable = 0 ").replace("gear.ratio1 = 3000 ", "gear.ratio1 = 3100 "));
    assert!(said.len() == 3 && said.iter().all(|s| s.starts_with("Error")), "{said:?}");
    assert!(said[0].contains("gear.adjustable brings gear.ratio3 = 65535 into use: set it inside 200..8000."), "{said:?}");
    let (n, said) = read(
        t.replace("gear.adjustable = 1 ", "gear.adjustable = 0 ")
            .replace("gear.ratio3 = 65535 ", "gear.ratio3 = 1500 ")
            .replace("gear.ratio4 = 0 ", "gear.ratio4 = 1200 ")
            .replace("gear.ratio5 = 0 ", "gear.ratio5 = 1000 "),
    );
    assert_eq!((n, said), (4, Vec::new()));
    // the same for a car of the other games: the level is the third number of the top speed line
    let mut car = car();
    car.spec.gearbox.adjustable = Some(true);
    car.spec.gearbox.top_speed_kmh = Some([150.0, 300.0, 250.0]);
    let t = export(&car);
    let (e, said) = edits(&car, &t.replace("car.spec.gearbox.final_drive = 3.545 ", "car.spec.gearbox.final_drive = 4 "));
    assert!(e.len() == 1 && said.len() == 1 && said[0].contains("set from the top speed setting") && said[0].contains("adjustable to no"), "{said:?}");
    let (e, said) = edits(
        &car,
        &t.replace("car.spec.gearbox.final_drive = 3.545 ", "car.spec.gearbox.final_drive = 4 ").replace("car.spec.gearbox.adjustable = yes", "car.spec.gearbox.adjustable = no"),
    );
    assert_eq!((e.len(), said), (2, Vec::new()));
}

#[test]
fn two_cars_with_edited_tire_sizes_do_not_change_each_other() {
    let mut d = db();
    let edit = |slot: &str, v: i64| RowEdit {
        slot: slot.into(),
        field: "width".into(),
        value: v,
    };
    // All four tires rows name size row 0. Car 0 widens its front tires, car 1 its rear.
    gt2_apply(&mut d, 0, &[edit("tire_size_front", 24)]).unwrap();
    gt2_apply(&mut d, 1, &[edit("tire_size_rear", 30)]).unwrap();
    let width = |d: &CarRows, car: usize, front: bool| {
        let c = &d.cars[car];
        let size = if front {
            d.tires_front[usize::from(c.part_tires_front)].size
        } else {
            d.tires_rear[usize::from(c.part_tires_rear)].size
        };
        d.tire_size[usize::from(size)].width
    };
    assert_eq!(
        [width(&d, 0, true), width(&d, 0, false), width(&d, 1, true), width(&d, 1, false)],
        [24, 22, 22, 30]
    );
    assert_eq!(d.tire_size[0], db().tire_size[0], "the stock row is as it was");
    assert_eq!(d.tire_size.len(), 3);
    // A second edit of a row that is now the car's own changes it in place.
    gt2_apply(&mut d, 0, &[edit("tire_size_front", 25)]).unwrap();
    assert_eq!((d.tire_size.len(), width(&d, 0, true)), (3, 25));
    // Two cars that share one tires row: the row is copied first, then the size.
    let mut s = db();
    s.cars[1].part_tires_front = 0;
    gt2_apply(&mut s, 1, &[edit("tire_size_front", 28)]).unwrap();
    assert_eq!((s.cars[0].part_tires_front, s.cars[1].part_tires_front), (0, 2));
    assert_eq!([width(&s, 0, true), width(&s, 1, true), width(&s, 0, false)], [22, 28, 22]);
}
