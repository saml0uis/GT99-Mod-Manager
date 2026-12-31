use super::course::{Course, Light, Lighting};
use super::*;
use crate::format::codec::encode_blocks;

fn course(lighting: Option<Lighting>) -> Course {
    Course {
        id: "test-course".into(),
        names: vec![("en".into(), "Test".into())],
        length_m: Some(1000.0),
        cells: Vec::new(),
        materials: Vec::new(),
        shared: Vec::new(),
        resident: Vec::new(),
        lods: Vec::new(),
        scene: None,
        lighting,
        exposure: None,
        time: None,
        look: None,
        resident_draw: Vec::new(),
        sky_light: None,
    }
}

#[test]
fn course_version_1_reads_and_others_are_refused() {
    // A version 1 course: every one was written with no lighting, the same bytes in both layouts.
    let old = encode_blocks(&course(None)).unwrap();
    assert_eq!(Course::decode_version(1, &old).unwrap(), course(None));
    assert_eq!(
        Course::decode_version(Kind::Course.version(), &old).unwrap(),
        course(None)
    );
    // Lighting under version 1 is a layout no build wrote.
    let lit = course(Some(Lighting {
        car_lights: vec![Light {
            on: true,
            ..Light::default()
        }],
        ..Lighting::default()
    }));
    let now = encode_blocks(&lit).unwrap();
    assert_eq!(Course::decode_version(2, &now).unwrap(), lit);
    assert!(matches!(Course::decode_version(1, &now), Err(RecordError::Decode(_))));
    // The frame scale (added) round-trips; records written before it read None (codec 3.4, the installed
    // tests read the -looks installs).
    let scaled = Course {
        exposure: Some(2.0),
        ..lit.clone()
    };
    assert_eq!(
        Course::decode_version(2, &encode_blocks(&scaled).unwrap()).unwrap(),
        scaled
    );
    assert!(matches!(
        Course::decode_version(3, &old),
        Err(RecordError::Version {
            stored: 3,
            reads: 2,
            ..
        })
    ));
}

#[test]
fn course_time_is_added_and_older_records_read_none() {
    use super::course::TimeOfDay;
    let lit = course(None);
    let timed = Course {
        exposure: Some(2.0),
        time: Some(TimeOfDay::Dusk),
        ..lit.clone()
    };
    assert_eq!(
        Course::decode_version(2, &encode_blocks(&timed).unwrap()).unwrap(),
        timed
    );
    // (records written before the field read None: codec 3.4's `added` rule, checked by the installed tests on
    // the installs before GT3 data version 5 and GT4 data version 8)
    // the rules: GT3 dusk is checked first; GT4 night has no sun, dusk is the lamps under 23 degrees
    assert_eq!(TimeOfDay::gt3(0x88000), TimeOfDay::Dusk);
    assert_eq!(TimeOfDay::gt3(0x8000), TimeOfDay::Night);
    assert_eq!(TimeOfDay::gt3(0x7), TimeOfDay::Day);
    assert_eq!(TimeOfDay::gt4([0.0, 0.0, 0.0], 0x8000), TimeOfDay::Night);
    assert_eq!(TimeOfDay::gt4([0.5, -0.5, 0.5], 0), TimeOfDay::Night);
    let low = [0.9, 0.3, 0.0];
    assert_eq!(TimeOfDay::gt4(low, 0x8000), TimeOfDay::Dusk);
    assert_eq!(TimeOfDay::gt4(low, 0), TimeOfDay::Day);
    assert_eq!(TimeOfDay::gt4([0.5, 0.8, 0.0], 0x8000), TimeOfDay::Day);
    // GT1 and GT2 say it by their reflection image
    let mut gt2 = lit.clone();
    assert_eq!(TimeOfDay::of_course(&gt2), None);
    gt2.scene = Some(super::course::Scene {
        crs_index: 0,
        crs_flags: 0,
        car_light: Default::default(),
        sky: Default::default(),
        reflection: super::course::Reflection::Night,
        parallax: None,
        draw: Default::default(),
    });
    assert_eq!(TimeOfDay::of_course(&gt2), Some(TimeOfDay::Night));
}
