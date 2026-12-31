use super::seat_walls::height_beside;
use super::*;

/// The road's height at a wall's foot: on the triangle, beside its edge, not beyond the reach, and along a slope.
#[test]
fn the_height_of_the_road_beside_a_foot() {
    let road = [[0.0, 10.0, 0.0], [100.0, 10.0, 0.0], [0.0, 10.0, 100.0]];
    assert_eq!(height_beside(&road, 20.0, 20.0, 3.0), Some(10.0));
    assert_eq!(height_beside(&road, 20.0, -2.0, 3.0), Some(10.0));
    assert_eq!(height_beside(&road, 20.0, -4.0, 3.0), None);
    let slope = [[0.0, 0.0, 0.0], [100.0, 10.0, 0.0], [0.0, 0.0, 100.0]];
    assert!((height_beside(&slope, 50.0, -1.0, 3.0).expect("beside") - 5.0).abs() < 1e-9);
}

#[test]
fn class_shade_and_levels() {
    assert_eq!(ps1_class_shade(0), [255, 255]);
    assert_eq!(ps1_class_shade(1), [0, 255]);
    assert_eq!(ps1_class_shade(2), [0, 0]);
    let l = SkyLightRec {
        shadow: [1.5, 0.5],
        no_sun: [0.8, 0.0, 0.3],
        no_sky: [0.6, 0.0, 0.1],
        ambient: None,
    };
    // open road: every term whole; no sky: K; sun blocked, sky open: S + K - S K ... as the law says
    assert!((l.term(0, 1.0, 1.0) - 1.0).abs() < 1e-6);
    assert!((l.term(0, 0.0, 0.0) - 0.6).abs() < 1e-6);
    assert!((l.term(0, 0.0, 1.0) - (0.6 + 0.4 * 0.8)).abs() < 1e-6);
    assert!((l.term(1, 0.0, 1.0)).abs() < 1e-6);
    assert!((l.shadow_factor(1.0, 1.0) - 1.5).abs() < 1e-6);
    assert!((l.shadow_factor(0.0, 1.0) - 0.5).abs() < 1e-6);
    assert!(l.shadow_factor(1.0, 0.0).abs() < 1e-6);
}
