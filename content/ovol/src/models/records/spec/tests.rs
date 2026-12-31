use super::*;

#[test]
fn values_sorted_rim_as_radius() {
    let mut s = CarSpec::default();
    s.body.mass_kg = Some(1430.0);
    s.body.track_m[1] = Some(1.51);
    s.engine.rated.power_w = Some(224_000.0);
    s.engine.rated.torque_nm = Some(392.0);
    s.tires[0].size.rim_m = Some(0.4572);
    let got = values_of(&s);
    let want = [
        ("mass", 1430.0, "kg"),
        ("power", 224_000.0, "W"),
        ("tire_rim_radius_front", 0.2286, "m"),
        ("torque", 392.0, "N m"),
        ("track_rear", 1.51, "m"),
    ];
    assert_eq!(got.len(), want.len());
    for ((n, v, u), (wn, wv, wu)) in got.iter().zip(want) {
        assert_eq!((n.as_str(), u.as_str()), (wn, wu));
        assert_eq!(v.to_bits(), f64::to_bits(wv), "{n}");
    }
}

#[test]
fn tunable_paths_named() {
    assert_eq!(tunable("body.inertia.yaw_kgm2").map(|t| t.0), Some(PathType::Number));
    assert!(
        tunable("chassis.yaw_damping").is_none(),
        "a new input is one more contract entry"
    );
}
