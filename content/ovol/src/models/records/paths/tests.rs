use super::*;
use crate::models::records::spec::{CarSpec, TUNABLE};

#[test]
fn set_by_path() {
    let mut s = CarSpec::default();
    s.set("engine.rated.power_w", &Value::Number(224_000.0)).unwrap();
    s.set("tires.1.size.width_m", &Value::Number(0.245)).unwrap();
    s.set(
        "gearbox.ratios",
        &Value::List(vec![Value::Number(3.5), Value::Number(2.1)]),
    )
    .unwrap();
    s.set("gearbox.ratios.3", &Value::Number(1.0)).unwrap();
    assert_eq!(s.engine.rated.power_w, Some(224_000.0));
    assert_eq!(s.tires[1].size.width_m, Some(0.245));
    assert_eq!(s.gearbox.ratios, Some(vec![3.5, 2.1, 0.0, 1.0]));
    assert!(s.set("engine.no_such", &Value::Number(1.0)).is_err());
    assert!(s.set("engine.rated.power_w", &Value::Text("x".into())).is_err());
    let mut out = Vec::new();
    <crate::models::records::car::Description as Paths>::paths("", &mut out);
    let mut d = crate::models::records::car::Description::default();
    d.set("kind", &Value::Text("race".into())).unwrap();
    d.set("year", &Value::Int(1998)).unwrap();
    assert!(d.set("year", &Value::Int(70_000)).is_err(), "u16 range");
    assert_eq!(d.year, Some(1998));
}

#[test]
fn tunable_paths_are_paths() {
    let mut out = Vec::new();
    <CarSpec as Paths>::paths("", &mut out);
    for (p, _, _) in TUNABLE {
        assert!(known(p, &out).is_some(), "tunable path {p} is not a spec path");
    }
    let r = registry();
    assert!(known("car.spec.gearbox.ratios.2", &r).is_some());
    assert!(known("course.scene.sky.index", &r).is_some());
    assert!(known("physics.length_m", &r).is_some());
    assert!(known("car.visual", &r).is_none());
}

use crate::models::records::car::{CarFacts, Description};
use crate::models::records::course::{Course, Physics};

/// Sets a made-up value at every path of `T` (two items in every list) and gives the paths that took one. A
/// path under a part with no blank value (a course's scene) is left out: nothing can start it from a path.
fn fill<T: Paths>(x: &mut T) -> Vec<String> {
    let mut all = Vec::new();
    T::paths("", &mut all);
    let mut set = Vec::new();
    let mut n = 0usize;
    for item in 0..2 {
        for (path, leaf) in &all {
            if item == 1 && !path.contains('*') {
                continue;
            }
            let path = path.replace('*', &item.to_string());
            n += 1;
            let v = match leaf {
                Leaf::Number => Value::Number(n as f64 + 0.5),
                Leaf::Int => Value::Int((n % 100) as i64),
                Leaf::Bool => Value::Bool(n.is_multiple_of(2)),
                Leaf::Text => Value::Text(format!("t{n}")),
                Leaf::Enum(names) => Value::Text(names[n % names.len()].to_string()),
                Leaf::List => continue,
            };
            match x.set(&path, &v) {
                Ok(()) => set.push(path),
                Err(e) if e.0.contains("no blank value") => {}
                Err(e) => panic!("{path}: {e}"),
            }
        }
    }
    set
}

/// `leaves` of a filled value, each read back by `value`, then set on `blank`: the same value again.
fn round<T: Paths + PartialEq + std::fmt::Debug>(filled: &T, mut blank: T, set: &[String]) {
    let mut leaves = Vec::new();
    filled.leaves("", &mut leaves);
    assert!(!leaves.is_empty() && leaves.len() <= set.len(), "{} leaves", leaves.len());
    for (path, v) in &leaves {
        assert_eq!(filled.value(path).as_ref(), Some(v), "{path}");
        blank.set(path, v).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    assert_eq!(&blank, filled);
    // Every path that was set reads a value.
    for path in set {
        assert!(filled.value(path).is_some(), "{path} reads nothing");
    }
    assert_eq!(filled.value("no_such"), None);
    assert_eq!(filled.value(""), None);
}

fn course() -> Course {
    Course {
        id: "test-course".into(),
        names: Vec::new(),
        length_m: None,
        cells: Vec::new(),
        materials: Vec::new(),
        shared: Vec::new(),
        resident: Vec::new(),
        lods: Vec::new(),
        scene: None,
        lighting: None,
        exposure: None,
        time: None,
        look: None,
        resident_draw: Vec::new(),
        sky_light: None,
    }
}

fn scened() -> Course {
    use crate::models::records::course::{Reflection, Scene};
    Course {
        scene: Some(Scene {
            crs_index: 0,
            crs_flags: 0,
            car_light: Default::default(),
            sky: Default::default(),
            reflection: Reflection::Day,
            parallax: None,
            draw: Default::default(),
        }),
        ..course()
    }
}

fn physics() -> Physics {
    Physics {
        id: "test-course".into(),
        length_m: 0.0,
        length_raw: 0,
        unit_m: 0.0,
        road_points: Vec::new(),
        road_tris: Vec::new(),
        road_surface: Vec::new(),
        road_flags: Vec::new(),
        road_section: Vec::new(),
        walls: Vec::new(),
        sections: Vec::new(),
        timing: Vec::new(),
        grid: Vec::new(),
        starts: Vec::new(),
        grid_unit_m: 0.0,
        grid_heading_raw: 0,
        ai_lines: Vec::new(),
        surfaces: None,
        route_marks: None,
        pit_lines: None,
        ai_file: None,
        sector_sets: Vec::new(),
        road_shade: Vec::new(),
        snow: false,
    }
}

#[test]
fn value_then_set_gives_the_record_again() {
    let mut s = CarSpec::default();
    let set = fill(&mut s);
    assert!(set.len() > 150, "{}", set.len());
    round(&s, CarSpec::default(), &set);
    let mut d = Description::default();
    let set = fill(&mut d);
    round(&d, Description::default(), &set);
    let mut f = CarFacts::default();
    let set = fill(&mut f);
    round(&f, CarFacts::default(), &set);
    let mut c = course();
    let set = fill(&mut c);
    assert!(set.len() > 20, "{}", set.len());
    round(&c, course(), &set);
    // With a scene to start from, its paths fill too.
    let mut c = scened();
    let set = fill(&mut c);
    assert!(set.iter().any(|p| p == "scene.sky.index"));
    round(&c, scened(), &set);
    let mut p = physics();
    let set = fill(&mut p);
    assert!(set.len() > 10, "{}", set.len());
    round(&p, physics(), &set);
}

#[test]
fn value_reads_what_set_wrote() {
    let mut s = CarSpec::default();
    assert_eq!(s.value("engine.rated.power_w"), None, "an unset field reads nothing");
    s.set("engine.rated.power_w", &Value::Number(224_000.0)).unwrap();
    assert_eq!(s.value("engine.rated.power_w"), Some(Value::Number(224_000.0)));
    s.set("gearbox.ratios", &Value::List(vec![Value::Number(3.5), Value::Number(2.1)]))
        .unwrap();
    assert_eq!(s.value("gearbox.ratios.1"), Some(Value::Number(2.1)));
    assert_eq!(s.value("gearbox.ratios.2"), None);
    assert_eq!(
        s.value("gearbox.ratios"),
        Some(Value::List(vec![Value::Number(3.5), Value::Number(2.1)]))
    );
    s.set("drivetrain.layout", &Value::Text("awd".into())).unwrap();
    assert_eq!(s.value("drivetrain.layout"), Some(Value::Text("awd".into())));
    s.set("engine.torque_curve", &Value::Curve(vec![[1000.0, 210.5], [2000.0, 274.5]]))
        .unwrap();
    let mut leaves = Vec::new();
    s.leaves("car.spec", &mut leaves);
    let names: Vec<&str> = leaves.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "car.spec.engine.torque_curve",
            "car.spec.engine.rated.power_w",
            "car.spec.gearbox.ratios",
            "car.spec.drivetrain.layout"
        ]
    );
}
