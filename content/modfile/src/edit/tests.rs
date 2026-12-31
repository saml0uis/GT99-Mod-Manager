use super::*;
use crate::Level;

type Files = BTreeMap<String, Vec<u8>>;

fn folder(base: &CarBase<'_>) -> Files {
    export_car(base).unwrap().into_iter().collect()
}

fn read(base: &CarBase<'_>, files: &BTreeMap<String, Vec<u8>>) -> (Edit, Faults) {
    let mut f = Faults::default();
    let e = diff_car(base, files, &BTreeSet::new(), "cars/gt2-test/", &texture::plain, &mut f);
    (e, f)
}

#[test]
fn an_untouched_folder_is_an_empty_edit_and_the_base_again() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase {
        car: &car,
        textures: &tex,
        rows: None,
    };
    let files = folder(&base);
    assert_eq!(
        files.keys().map(String::as_str).collect::<Vec<_>>(),
        ["paints.txt", "specs.txt", "textures/t00.p00.png", "textures/t00.p02.png"]
    );
    assert_eq!(export_car(&base).unwrap(), export_car(&base).unwrap(), "the same bytes each time");
    let (edit, faults) = read(&base, &files);
    assert_eq!(faults, Faults::default());
    assert!(edit.is_empty());
    let done = apply_car(&base, &edit, &texture::plain).unwrap();
    assert_eq!((&done.car, &done.textures, &done.rows), (&car, &tex, &None));
    // The pictures saved again by another program (other PNG bytes, the same texels): still no edit.
    let mut resaved = files.clone();
    for (name, bytes) in resaved.iter_mut().filter(|f| f.0.ends_with(".png")) {
        let p = texture::read_png(bytes).unwrap();
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, p.width, p.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::High);
            enc.set_filter(png::Filter::Paeth);
            let mut wr = enc.write_header().unwrap();
            wr.write_image_data(&p.rgba).unwrap();
        }
        assert_ne!(&out, bytes, "{name}: other bytes");
        *bytes = out;
    }
    assert!(read(&base, &resaved).0.is_empty());
}

#[test]
fn edits_of_every_kind_come_back_and_apply() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase {
        car: &car,
        textures: &tex,
        rows: None,
    };
    let mut files = folder(&base);
    let edit_text = |files: &mut BTreeMap<String, Vec<u8>>, name: &str, from: &str, to: &str| {
        let t = String::from_utf8(files[name].clone()).unwrap();
        assert!(t.contains(from), "{from}");
        files.insert(name.to_string(), t.replacen(from, to, 1).into_bytes());
    };
    edit_text(&mut files, "specs.txt", "car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 1660");
    edit_text(&mut files, "paints.txt", "paint.0.name = Bayside Blue", "paint.0.name = Sunset");
    let mut pic = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    pic.rgba[4..8].copy_from_slice(&[1, 2, 3, 255]);
    files.insert("textures/t00.p00.png".into(), texture::png(&pic).unwrap());
    let (edit, faults) = read(&base, &files);
    assert_eq!(faults, Faults::default());
    assert_eq!((edit.fields.len(), edit.paints.len(), edit.textures.len()), (1, 1, 1));
    let done = apply_car(&base, &edit, &texture::plain).unwrap();
    assert_eq!(done.car.spec.body.mass_kg, Some(1660.0));
    assert_eq!(done.car.visual.paints[0].name, "Sunset");
    assert_eq!(done.notes.new_textures, [(0, 0, 1)]);
    // The new records export as the folder the player made, and that folder is no edit on them.
    let after = CarBase {
        car: &done.car,
        textures: &done.textures,
        rows: None,
    };
    let again = folder(&after);
    assert_eq!(texture::read_png(&again["textures/t01.p00.png"]).unwrap(), pic);
    assert!(read(&after, &again).0.is_empty());
    // A stored Edit applies to the same records as the folder did.
    assert_eq!(apply_car(&base, &edit, &texture::plain).unwrap(), done);
    // The fast path: a file marked unchanged is not read, whatever it holds.
    let mut f = Faults::default();
    let skip: BTreeSet<String> = files.keys().cloned().collect();
    assert!(diff_car(&base, &files, &skip, "", &texture::plain, &mut f).is_empty());
}

#[test]
fn a_new_paint_with_its_own_picture() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase {
        car: &car,
        textures: &tex,
        rows: None,
    };
    let mut files = folder(&base);
    let mut t = String::from_utf8(files["paints.txt"].clone()).unwrap();
    t.push_str("paint.2.from = 0\npaint.2.name = Orange\n");
    files.insert("paints.txt".into(), t.into_bytes());
    // Without its picture: a note that names the file, and the paint is a plain copy.
    let (edit, faults) = read(&base, &files);
    assert_eq!(faults.errors(), 0);
    assert_eq!(faults.0.len(), 1, "{faults:?}");
    assert!(faults.0[0].file.ends_with("textures/t00.p04.png") && faults.0[0].level == Level::Warning);
    assert_eq!(edit.paints.len(), 2);
    // With its picture, recolored: the new group's palette changes, the copied paint's does not.
    let mut pic = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    let first: [u8; 4] = pic.rgba[0..4].try_into().unwrap();
    for c in pic.rgba.chunks_exact_mut(4).take(4 * 8) {
        if c == first {
            c.copy_from_slice(&[250, 120, 10, 255]);
        }
    }
    files.insert("textures/t00.p04.png".into(), texture::png(&pic).unwrap());
    let (edit, faults) = read(&base, &files);
    assert_eq!(faults, Faults::default());
    assert_eq!(edit.textures.len(), 1);
    let done = apply_car(&base, &edit, &texture::plain).unwrap();
    let Pixels::Palette { palettes, .. } = &done.textures.textures[0].pixels else { panic!() };
    let Pixels::Palette { palettes: old, .. } = &tex.textures[0].pixels else { panic!() };
    assert_eq!(&palettes[..4], &old[..], "the game's palettes are as they were");
    assert_eq!(palettes[4].iter().filter(|c| **c == [250, 120, 10, 255]).count(), 1);
    assert_eq!(done.car.visual.paints.len(), 3);
}

#[test]
fn faults_name_the_file() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase {
        car: &car,
        textures: &tex,
        rows: None,
    };
    let files = folder(&base);
    let one = |change: &dyn Fn(&mut Files)| {
        let mut f = files.clone();
        change(&mut f);
        let (_, faults) = read(&base, &f);
        assert_eq!(faults.0.len(), 1, "{faults:?}");
        faults.0[0].to_string()
    };
    assert_eq!(
        one(&|f| drop(f.remove("specs.txt"))),
        "cars/gt2-test/specs.txt: the file is missing. Export again to get it back."
    );
    assert_eq!(
        one(&|f| drop(f.remove("textures/t00.p02.png"))),
        "cars/gt2-test/textures/t00.p02.png: the file is missing. Export again to get it back."
    );
    assert_eq!(
        one(&|f| drop(f.insert("textures/t00.p00.png".into(), b"GIF89a".to_vec()))),
        "cars/gt2-test/textures/t00.p00.png: not a PNG picture. Save it as PNG."
    );
    let big = texture::png(&Picture { width: 16, height: 8, rgba: vec![0; 16 * 8 * 4] }).unwrap();
    assert_eq!(
        one(&|f| drop(f.insert("textures/t00.p00.png".into(), big.clone()))),
        "cars/gt2-test/textures/t00.p00.png: 16 x 8, the car's picture is 8 x 4. Keep the size."
    );
    assert!(one(&|f| drop(f.insert("specs.txt".into(), vec![0xff, 0xfe, 0x00]))).contains("not plain text"));
    assert!(one(&|f| drop(f.insert("textures/extra.png".into(), big.clone()))).contains("not one of the car's pictures"));
    // A stored Edit for another car, or one that does not fit, is refused.
    let (mut edit, _) = read(&base, &files);
    edit.base = "gt2-other".into();
    assert!(apply_car(&base, &edit, &texture::plain).is_err());
    edit.base = car.id.clone();
    edit.rows.push(RowEdit { slot: "engine".into(), field: "rev_limit".into(), value: 1 });
    assert!(apply_car(&base, &edit, &texture::plain).is_err());
}
