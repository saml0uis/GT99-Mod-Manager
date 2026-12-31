use super::*;

/// A small track: two names, an exposure and a time of day, over the texture module's test set (its
/// material and palette picture).
pub(crate) fn track() -> (Course, TexSet) {
    let (set, tex) = crate::texture::tests::set();
    let course = Course {
        id: "gt4-test".into(),
        names: vec![("en-US".into(), "Test Ring #1".into()), ("ja".into(), "テスト".into())],
        length_m: Some(2000.0),
        cells: Vec::new(),
        materials: set.materials,
        shared: set.meshes,
        resident: Vec::new(),
        lods: Vec::new(),
        scene: None,
        lighting: None,
        exposure: Some(1.0),
        time: Some(ovol::models::records::course::TimeOfDay::Day),
        look: None,
        resident_draw: Vec::new(),
        sky_light: None,
    };
    (course, tex)
}

fn read(course: &Course, text: &str) -> (Vec<FieldEdit>, Vec<String>) {
    let mut f = Faults::default();
    let e = diff_text(course, text, FILE, &mut f);
    (e, f.0.into_iter().map(|x| x.text).collect())
}

#[test]
fn the_text_read_back_is_no_edit_and_each_line_is_its_edit() {
    let (c, _) = track();
    let t = export_text(&c);
    assert_eq!(
        t,
        format!(
            "gtl-track 1 gt4-test\nname.en-US = Test Ring #1\nname.ja = テスト\n{:<52}  # 0.5..4\n{:<52}  # day dusk night\n",
            "course.exposure = 1", "course.time = day"
        )
    );
    assert_eq!(read(&c, &t), (Vec::new(), Vec::new()));
    // comments, spaces and blank lines are the player's
    assert_eq!(read(&c, &t.replace("# 0.5..4", "# mine").replace(" = ", "=").replace('\n', "\n\n")), (Vec::new(), Vec::new()));
    // both ends of the range, a choice and a name: each is exactly that edit, and applies
    for (from, to, path, value) in [
        ("course.exposure = 1", "course.exposure = 0.5", "course.exposure", Value::Number(0.5)),
        ("course.exposure = 1", "course.exposure = 4", "course.exposure", Value::Number(4.0)),
        ("course.time = day", "course.time = night", "course.time", Value::Text("night".into())),
        ("name.en-US = Test Ring #1", "name.en-US = My Ring # 2", "name.en-US", Value::Text("My Ring # 2".into())),
    ] {
        let (edits, said) = read(&c, &t.replace(from, to));
        assert_eq!((edits.as_slice(), said), (&[FieldEdit { path: path.into(), value }][..], Vec::new()), "{to}");
        let mut copy = c.clone();
        apply_one(&mut copy, &edits[0]).unwrap();
        assert!(export_text(&copy).contains(&format!("{to} ")) || export_text(&copy).contains(&format!("{to}\n")), "{to}");
        assert_eq!(read(&copy, &export_text(&copy)), (Vec::new(), Vec::new()));
    }
}

#[test]
fn every_line_a_player_may_change_is_written() {
    use ovol::models::records::course::{Light, Lighting, Reflection, Scene, Sky};
    let (mut c, _) = track();
    // (a night light stores small negative terms: a stock value)
    let light = Light { toward: [0.0, 1.0, 0.0], colors: [[1.0, 0.9, 0.8, 1.0], [-0.21, 0.0, 0.1, 1.0], [0.0; 4]], on: true };
    c.lighting = Some(Lighting {
        car_lights: vec![light; 4],
        scene_lights: vec![light; 4],
        shadow_color: Some([0.0, 0.0, 0.0, 1.0]),
        ..Default::default()
    });
    c.scene = Some(Scene {
        crs_index: 0,
        crs_flags: 0,
        car_light: Default::default(),
        sky: Sky::default(),
        reflection: Reflection::Day,
        parallax: None,
        draw: Default::default(),
    });
    let t = export_text(&c);
    let names: Vec<&str> = t.lines().skip(1).filter_map(|l| l.split(" = ").next()).collect();
    for pattern in LIMITS.iter().map(|l| l.0).chain(CHOICES.iter().copied()) {
        assert!(names.iter().any(|n| glob(pattern, n)), "no line for {pattern}:\n{t}");
    }
    assert!(t.contains("course.lighting.car_lights.1.colors = 1:0.9:0.8:1 -0.21:0:0.1:1 0:0:0:0"), "{t}");
    // the stock text is no edit, and one changed number of a colors line is that edit
    assert_eq!(read(&c, &t), (Vec::new(), Vec::new()));
    let (edits, said) = read(&c, &t.replace("car_lights.1.colors = 1:0.9:0.8:1", "car_lights.1.colors = 2:0.9:0.8:1"));
    assert!(said.is_empty() && edits.len() == 1 && edits[0].path == "course.lighting.car_lights.1.colors", "{edits:?} {said:?}");
    let mut copy = c.clone();
    apply_one(&mut copy, &edits[0]).unwrap();
    assert_eq!(copy.lighting.as_ref().unwrap().car_lights[1].colors[0][0], 2.0);
    // no fog and no lamp lines: nothing draws from them
    assert!(!t.contains("fog") && !t.contains("lamps"), "{t}");
}

#[test]
fn what_a_strangers_text_must_not_do() {
    let (c, _) = track();
    let t = export_text(&c);
    for (from, to, want) in [
        ("course.exposure = 1", "course.exposure = 0.49", "course.exposure: 0.49 is under 0.5."),
        ("course.exposure = 1", "course.exposure = 4.01", "course.exposure: 4.01 is over 4."),
        ("course.exposure = 1", "course.exposure = 1e300", "is over 4."),
        ("course.exposure = 1", "course.exposure = nan", "course.exposure: 'nan' is not a number."),
        ("course.exposure = 1", "course.exposure = 1 2", "is not a number"),
        ("course.exposure = 1", "# course.exposure = 1", "course.exposure is missing."),
        ("course.exposure = 1", "course.exposure = 1\ncourse.exposure = 2", "is set twice"),
        ("course.time = day", "course.time = noon", "'noon' is not one of day dusk night."),
        ("course.time = day", "course.time = day\ncourse.length_m = 5", "no such line: 'course.length_m'"),
        ("course.time = day", "course.time = day\ncourse.materials.0.name = x", "no such line"),
        ("course.time = day", "course.time = day\nname.fr = Circuit", "a name in a new language cannot be added here"),
        ("course.time = day", "course.time = day\nhello", "is not 'name = value'"),
        ("name.en-US = Test Ring #1", "name.en-US =", "name.en-US is empty"),
        ("gtl-track 1 gt4-test", "gtl-track 1 gt4-other", "this is not the track file of gt4-test"),
    ] {
        let (edits, said) = read(&c, &t.replace(from, to));
        assert!(said.len() == 1 && said[0].contains(want), "{to}: {said:?}");
        assert!(edits.is_empty() || to.contains("exposure = 1\n"), "{to}: {edits:?}");
    }
    // a line nobody may change cannot be set by an Edit made by hand either
    let mut copy = c.clone();
    for path in ["course.length_m", "course.id", "name.fr", "course.exposure.0"] {
        assert!(apply_one(&mut copy, &FieldEdit { path: path.into(), value: Value::Number(1.0) }).is_err(), "{path}");
    }
    assert!(apply_one(&mut copy, &FieldEdit { path: "course.exposure".into(), value: Value::Number(9.0) }).is_err());
    assert_eq!(copy, c);
}

#[test]
fn a_track_exported_and_read_back_is_the_base() {
    let (c, tex) = track();
    let base = TrackBase { course: &c, textures: &tex, cells: &[] };
    let files: BTreeMap<String, Vec<u8>> = export_track(&base).unwrap().into_iter().collect();
    assert_eq!(files.keys().map(String::as_str).collect::<Vec<_>>(), ["textures/t00.p00.png", "textures/t00.p02.png", "track.txt"]);
    let mut f = Faults::default();
    let edit = diff_track(&base, &files, &BTreeSet::new(), "tracks/gt4-test/", &texture::plain, &mut f);
    assert_eq!((f, edit.is_empty()), (Faults::default(), true));
    let same = apply_track(&base, &edit, &texture::plain).unwrap();
    assert_eq!((&same.course, &same.textures), (&c, &tex));
    // one texel painted and one line changed: exactly those, and the new records export what was painted
    let mut mine = files.clone();
    let mut pic = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    pic.rgba[4..8].copy_from_slice(&[1, 2, 3, 255]);
    mine.insert("textures/t00.p00.png".into(), texture::png(&pic).unwrap());
    mine.insert(FILE.into(), export_text(&c).replace("course.exposure = 1", "course.exposure = 2").into_bytes());
    let mut f = Faults::default();
    let edit = diff_track(&base, &mine, &BTreeSet::new(), "tracks/gt4-test/", &texture::plain, &mut f);
    assert_eq!((f.errors(), edit.fields.len(), edit.textures.len()), (0, 1, 1), "{f:?}");
    let done = apply_track(&base, &edit, &texture::plain).unwrap();
    assert_eq!(done.course.exposure, Some(2.0));
    let after = TrackBase { course: &done.course, textures: &done.textures, cells: &[] };
    let again: BTreeMap<String, Vec<u8>> = export_track(&after).unwrap().into_iter().collect();
    assert!(again.values().any(|b| texture::read_png(b).is_ok_and(|p| p == pic)));
    // a picture that is gone, one that is none, and an Edit for another track
    let mut gone = files.clone();
    gone.remove("textures/t00.p02.png");
    gone.insert("textures/t00.p00.png".into(), b"GIF89a".to_vec());
    let mut f = Faults::default();
    diff_track(&base, &gone, &BTreeSet::new(), "", &texture::plain, &mut f);
    assert_eq!(f.errors(), 2, "{f:?}");
    assert!(apply_track(&base, &TrackEdit { base: "gt4-other".into(), ..TrackEdit::default() }, &texture::plain).is_err());
}
