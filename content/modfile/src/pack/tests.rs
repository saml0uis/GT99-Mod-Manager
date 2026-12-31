use std::collections::BTreeSet;

use super::changes::{HEAD, MAX_NEW, split};
use super::pictures::patch_pngs;
use super::*;
use crate::text::Lines;
use crate::texture::{self, Picture, TexOp};
use crate::edit::export_car;

const NO: &dyn Fn(&str) -> bool = &|_| false;
const NAMES: &dyn Fn(&str) -> bool = &|n: &str| n.starts_with("name.");

#[test]
fn only_the_changed_values() {
    let kind = Kind { text: NAMES, optional: &|n: &str| n == "new.left.out" };
    let fresh = "gtl-specs 1 gt2-test\nname.en-US = Blue Car #1\nmass = 1560        # kg, 100..9000\ncurve = 1000:210.8 2000:274.6 3000:300   # rpm:N.m\nyear = 1999\ngone = 1\npal = 000000ff 1c3fa0ff ffffffff 808080ff\nnote = 5   # five\nnew.left.out = 7\n";
    let player = "gtl-specs 1 gt2-test\n# my notes\nname.en-US = Red Car #1\nmass = 1400        # kg, 100..9000\ncurve = 1000:210.8 1500:250 2000:274.6 3000:300   # one more point\nyear = 2001 # mine\npal = 000000ff ff8000ff ffffffff 1c3fa0ff  # orange\nnote = 5   # my own words\nnew.line = a  b # c\n";
    let c = changes(fresh, player, kind).unwrap();
    // a list's kept items are named by their place, whatever its length; no comment of the player goes in
    assert_eq!(
        c,
        "gtl-changes 3\nitems name.en-US = Red = =\nval mass = 1400\nitems curve = = 1500:250 =1 =2\nval year = 2001\ndrop gone\nitems pal = = ff8000ff = =1\nset new.line = a  b\n"
    );
    // (a file of the version before is read by the same code)
    assert_eq!(changed(fresh, &c.replace("gtl-changes 3", "gtl-changes 2"), NAMES).unwrap(), changed(fresh, &c, NAMES).unwrap());
    let back = changed(fresh, &c, NAMES).unwrap();
    let values = |t: &str| Lines::parse(t).lines.iter().map(|x| (x.name.clone(), split(&x.rest, NAMES(&x.name)).0.split_whitespace().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
    // (the line the player left out, and may, is the fresh one again)
    let mut want = values(player);
    want.insert(6, ("new.left.out".into(), "7".into()));
    assert_eq!((Lines::parse(&back).head, values(&back)), (Lines::parse(player).head, want));
    assert!(back.contains("mass = 1400        # kg, 100..9000\n") && back.contains("note = 5   # five\n"), "{back}");
    assert_eq!(changes(fresh, fresh, kind).unwrap(), "");
    // a changed comment alone is no change
    assert_eq!(changes(fresh, &fresh.replace("# five", "# 5!").replace("# rpm:N.m", ""), kind).unwrap(), "");
    // what does not fit the car is said, never guessed
    for (bad, why) in [
        ("val mass = 1", "does not start"),
        ("gtl-changes 1\nval mass = 1", "another version of the game"),
        ("gtl-changes 2\nval nothere = 1", "not a line of this file"),
        ("gtl-changes 2\nitems curve = = = = =", "has 3 items"),
        ("gtl-changes 2\nitems curve = =0 =3", "has 3 items"),
        ("gtl-changes 2\nitems curve = =x", "has 3 items"),
        ("gtl-changes 2\nval mass = 1\nval mass = 2", "changed twice"),
        ("gtl-changes 2\nset a.b = 1\nset a.b = 2", "changed twice"),
        ("gtl-changes 2\nmass = 1", "not a line of this file"),
        ("gtl-changes 2\nhello", "not a line of this file"),
    ] {
        let e = changed(fresh, bad, NO).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
    assert!(changes("h\na = 1\na = 2\n", "h\na = 1\n", kind).is_err());
}

/// A stranger's file of very many new lines is read in a moment (each name looked up, not searched for) and
/// refused past what a car can use.
#[test]
fn many_new_lines_take_no_time() {
    let lines = |n: usize| (0..n).fold(String::from("gtl-changes 2\n"), |s, k| s + &format!("set n{k:06} = 1\n"));
    let start = std::time::Instant::now();
    let all = changed("h\na = 1\n", &lines(MAX_NEW), NO).unwrap();
    assert_eq!(all.lines().count(), MAX_NEW + 2);
    assert!(changed("h\na = 1\n", &lines(MAX_NEW + 1), NO).unwrap_err().contains("adds over 20000 lines"));
    // (the search through a list took over a second for this many names; a set takes a few milliseconds)
    assert!(start.elapsed().as_millis() < 1000, "{:?}", start.elapsed());
}

fn manifest_of(base: &CarBase<'_>) -> Manifest {
    Manifest {
        name: "Mine".into(),
        tag: "mine".into(),
        game: "gt2".into(),
        folder_id: "0123456789abcdef".into(),
        items: vec![(ItemKind::Car, base.car.id.clone())],
        bases: folder::car_identity(base).unwrap().into_iter().map(|(p, h)| (base.car.id.clone(), p, h)).collect(),
        ..Manifest::default()
    }
}

/// The mod file of an edited folder gives the folder's Edit on another install of the same car, and holds no
/// run of the car's own data; an unchanged car gives no member at all.
#[test]
fn a_mod_file_is_the_changes_and_nothing_of_the_car() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let stock: BTreeMap<String, Vec<u8>> = export_car(&base).unwrap().into_iter().collect();
    let all: BTreeSet<String> = stock.keys().cloned().collect();
    assert_eq!(car_members(&base, &(stock.clone(), all), &texture::plain).unwrap().0, []);
    assert_eq!(car_members(&base, &(stock.clone(), BTreeSet::new()), &texture::plain).unwrap().0, []);
    let mut files = stock.clone();
    let edit_text = |files: &mut BTreeMap<String, Vec<u8>>, name: &str, from: &str, to: &str| {
        let t = String::from_utf8(files[name].clone()).unwrap();
        assert!(t.contains(from), "{from}");
        files.insert(name.to_string(), t.replacen(from, to, 1).into_bytes());
    };
    edit_text(&mut files, "specs.txt", "car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 1660");
    edit_text(&mut files, "paints.txt", "paint.0.name = Bayside Blue", "paint.0.name = Sunset\npaint.2.from = 0\npaint.2.name = Orange");
    let mut pic = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    pic.rgba[4..8].copy_from_slice(&[1, 2, 3, 255]);
    files.insert("textures/t00.p00.png".into(), texture::png(&pic).unwrap());
    let first: [u8; 4] = pic.rgba[0..4].try_into().unwrap();
    for c in pic.rgba.chunks_exact_mut(4).filter(|c| **c == first) {
        c.copy_from_slice(&[250, 120, 10, 255]);
    }
    files.insert("textures/t00.p04.png".into(), texture::png(&pic).unwrap());
    let mut faults = Faults::default();
    let edit = diff_car(&base, &files, &BTreeSet::new(), "", &texture::plain, &mut faults);
    assert_eq!((faults.errors(), edit.fields.len(), edit.textures.len()), (0, 1, 2), "{faults:?}");
    let members = car_members(&base, &(files.clone(), BTreeSet::new()), &texture::plain).unwrap().0;
    let names: Vec<&str> = members.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(
        names,
        ["paints.txt", "pictures.txt", "specs.txt", "textures/t00.p00.mask.png", "textures/t00.p00.png", "textures/t00.p04.mask.png", "textures/t00.p04.png"]
    );
    assert_eq!(String::from_utf8_lossy(&members[2].1), "gtl-changes 3\nval car.spec.body.mass_kg = 1660\n");
    assert_eq!(found_of_base(&base, &members).unwrap(), 0);
    // (the search does find the car: its own folder is full of it)
    let whole: Vec<(String, Vec<u8>)> = stock.clone().into_iter().collect();
    assert!(found_of_base(&base, &whole).unwrap() > 0);
    // every texel of a patch outside its mask is 0
    let (texels, mask) = (texture::read_png(&members[4].1).unwrap(), texture::read_png(&members[3].1).unwrap());
    assert!(texels.rgba.chunks_exact(4).zip(mask.rgba.chunks_exact(4)).all(|(t, m)| m[3] != 0 || t == [0, 0, 0, 0]));
    // The file, written and read as the other player's game does.
    let m = manifest_of(&base);
    let bytes = write(&m, &[(car.id.clone(), members.clone())]).unwrap();
    let (pack, faults) = parse(&bytes);
    assert_eq!(faults, Faults::default());
    assert_eq!((&pack.manifest.items, &pack.manifest.folder_id, pack.manifest.files.len()), (&m.items, &m.folder_id, 0));
    let mut faults = Faults::default();
    let got = read_car(&pack, &base, &texture::plain, &mut faults);
    assert_eq!((faults.errors(), &got), (0, &edit), "{faults:?}");
    // On another version of the car it is refused, and a member that is not the mod's is named.
    let mut other = car.clone();
    other.spec.body.mass_kg = Some(1.0);
    let mut faults = Faults::default();
    let none = read_car(&pack, &CarBase { car: &other, ..base }, &texture::plain, &mut faults);
    // (what the reader of a mod file can do about it: nothing to export, no changes to redo)
    assert_eq!(faults.0[0].text, "this mod was made from another version of gt2-test. It needs the same release of Gran Turismo 2. Ask its maker.");
    assert!(none.is_empty());
    let mut more = members.clone();
    more.push(("textures/t00.p02.png".into(), stock["textures/t00.p02.png"].clone()));
    more.push(("notes.txt".into(), b"hello".to_vec()));
    let (pack, faults) = parse(&write(&m, &[(car.id.clone(), more)]).unwrap());
    assert!(faults.0.iter().any(|f| f.file.ends_with("notes.txt") && f.text.contains("not part of a mod file")), "{faults:?}");
    let mut faults = Faults::default();
    read_car(&pack, &base, &texture::plain, &mut faults);
    assert!(faults.0.iter().any(|f| f.file.ends_with("t00.p02.png") && f.text.contains("not part of this car's changes")), "{faults:?}");
}

/// Three edits that used to carry the game's own values out as text: one color of a palette changed with a
/// note beside it, a palette of a new paint, and a list one item longer. Each is now the changed items only.
#[test]
fn a_changed_list_spells_out_only_what_changed() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let stock: BTreeMap<String, Vec<u8>> = export_car(&base).unwrap().into_iter().collect();
    let text = |name: &str| String::from_utf8(stock[name].clone()).unwrap();
    let line = |t: &str, name: &str| t.lines().find_map(|l| l.strip_prefix(&format!("{name} = "))).unwrap().to_string();
    let (paints_text, specs_text) = (text("paints.txt"), text("specs.txt"));
    let one_color = |pal: &str, k: usize, to: &str| pal.split(' ').enumerate().map(|(i, c)| if i == k { to } else { c }).collect::<Vec<_>>().join(" ");
    let (pal0, pal2) = (line(&paints_text, "palette.0.0"), line(&paints_text, "palette.0.2"));
    let mut files = stock.clone();
    let mine = paints_text.replace(&format!("palette.0.0 = {pal0}"), &format!("palette.0.0 = {}  # orange", one_color(&pal0, 1, "ff8000ff")))
        + &format!("paint.2.from = 1  # a copy of the white\npalette.0.4 = {}\n", one_color(&pal2, 3, "00ff00ff"));
    files.insert("paints.txt".into(), mine.into_bytes());
    let curve = "car.spec.engine.torque_curve = 1000:210.8 2000:274.6 3000:333.4";
    assert!(specs_text.contains(curve));
    files.insert("specs.txt".into(), specs_text.replace(curve, "car.spec.engine.torque_curve = 1000:210.8 1500:250 2000:274.6 3000:333.4").into_bytes());
    let members = car_members(&base, &(files.clone(), BTreeSet::new()), &texture::plain).unwrap().0;
    let member = |name: &str| String::from_utf8(members.iter().find(|m| m.0 == name).unwrap().1.clone()).unwrap();
    let kept = |n: usize, k: usize, to: &str| (0..n).map(|i| if i == k { to } else { "=" }).collect::<Vec<_>>().join(" ");
    assert_eq!(
        member("paints.txt"),
        format!("gtl-changes 3\nitems palette.0.0 = {}\nitems palette.0.4 = {}\nset paint.2.from = 1\n", kept(16, 1, "ff8000ff"), kept(16, 3, "00ff00ff"))
    );
    assert_eq!(member("specs.txt"), "gtl-changes 3\nitems car.spec.engine.torque_curve = = 1500:250 =1 =2\n");
    // none of the car's values is in them as text, nor any run of its data; the search does find the folder
    assert_eq!((text_found_of_base(&base, &members).unwrap(), found_of_base(&base, &members).unwrap()), (0, 0));
    let folder: Vec<(String, Vec<u8>)> = files.clone().into_iter().collect();
    assert!(text_found_of_base(&base, &folder).unwrap() > 100);
    // a member that spells a palette out, as the earlier format did, is found
    let spelled = vec![("paints.txt".to_string(), format!("{HEAD}\nitems palette.0.0 = {}\n", one_color(&pal0, 1, "ff8000ff")).into_bytes())];
    assert!(text_found_of_base(&base, &spelled).unwrap() >= 15);
    // and the other player's game reads the folder's Edit from them
    let mut faults = Faults::default();
    let edit = diff_car(&base, &files, &BTreeSet::new(), "", &texture::plain, &mut faults);
    assert_eq!((faults.errors(), edit.paints.len(), edit.fields.len()), (0, 3, 1), "{faults:?}");
    let (pack, faults) = parse(&write(&manifest_of(&base), &[(car.id.clone(), members)]).unwrap());
    assert_eq!(faults, Faults::default());
    let mut faults = Faults::default();
    assert_eq!((read_car(&pack, &base, &texture::plain, &mut faults), faults.errors()), (edit, 0), "{faults:?}");
}

fn tint(p: &Picture) -> Picture {
    let mut out = p.clone();
    for c in out.rgba.chunks_exact_mut(4).filter(|c| c[3] != 0) {
        (c[0], c[2]) = (c[0] / 2 + 100, c[2] / 2);
    }
    out
}

/// A tint over a palette picture goes into the mod file as its changed palette entries: no texel of it, so
/// the game's picture cannot be got back from the file. For a car and for a track, and a file of the version
/// before (texels and a mask) is still read.
#[test]
fn a_tinted_palette_picture_is_its_changed_colors_only() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let stock: BTreeMap<String, Vec<u8>> = export_car(&base).unwrap().into_iter().collect();
    let own = texture::read_png(&stock["textures/t00.p00.png"]).unwrap();
    let colors: BTreeSet<&[u8]> = own.rgba.chunks_exact(4).filter(|c| c[3] != 0).collect();
    let mut files = stock.clone();
    files.insert("textures/t00.p00.png".into(), texture::png(&tint(&own)).unwrap());
    let mut faults = Faults::default();
    let edit = diff_car(&base, &files, &BTreeSet::new(), "", &texture::plain, &mut faults);
    assert_eq!((faults.errors(), edit.textures.len()), (0, 1), "{faults:?}");
    let (members, whole) = car_members(&base, &(files.clone(), BTreeSet::new()), &texture::plain).unwrap();
    assert_eq!(members.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["pictures.txt"]);
    assert_eq!(whole, Vec::<String>::new());
    let text = String::from_utf8(members[0].1.clone()).unwrap();
    let line = text.strip_prefix("gtl-changes 3\nentries textures/t00.p00.png = ").unwrap_or_else(|| panic!("{text}"));
    // a color for each changed palette entry, and nothing that says where a texel is
    let entries: Vec<&str> = line.trim_end().split(' ').collect();
    assert!(!entries.is_empty() && entries.len() <= 16 * tex.textures.len().max(4) && entries.len() >= colors.len().min(1), "{text}");
    assert!(text.len() < 64 + 16 * entries.len() && text.matches('\n').count() == 2, "{text}");
    assert_eq!(found_of_base(&base, &members).unwrap(), 0);
    let m = manifest_of(&base);
    let read = |members: Vec<(String, Vec<u8>)>| {
        let (pack, mut faults) = parse(&write(&m, &[(car.id.clone(), members)]).unwrap());
        let edit = read_car(&pack, &base, &texture::plain, &mut faults);
        (edit, faults)
    };
    let (back, faults) = read(members.clone());
    assert_eq!((faults.errors(), &back), (0, &edit), "{faults:?}");
    // The version before wrote the texels: such a file gives the same edit.
    let TexOp::Patch(p) = &edit.textures[0] else { panic!() };
    let (texels, mask) = patch_pngs(p).unwrap();
    let old = vec![
        ("pictures.txt".to_string(), format!("gtl-changes 2\npatch textures/t00.p00.png = {} {}\n", p.x, p.y).into_bytes()),
        ("textures/t00.p00.mask.png".to_string(), mask),
        ("textures/t00.p00.png".to_string(), texels),
    ];
    let (back, faults) = read(old);
    assert_eq!((faults.errors(), &back), (0, &edit), "{faults:?}");
    // A stranger's entries: no color of the picture, one twice, not a color, a clear one with a color under it.
    let lines = |t: &str| vec![("pictures.txt".to_string(), format!("{HEAD}\nentries textures/t00.p00.png = {t}\n").into_bytes())];
    let first = entries[0];
    for (bad, want) in [
        ("900:0:ff8000ff", "900:0 is no color of the picture"),
        (&format!("{first} {first}"), "is changed twice"),
        ("0:0:red", "names no changed picture"),
        ("0:0:FF8000FF", "names no changed picture"),
        ("0:0:ff800000", "names no changed picture"),
        ("0:0:ff8000ff:1", "names no changed picture"),
        ("0:999:ff8000ff", "names no changed picture"),
        ("", "names no changed picture"),
    ] {
        let (edit, faults) = read(lines(bad));
        assert!(edit.is_empty() && faults.0.iter().any(|f| f.text.contains(want)), "{bad}: {faults:?}");
    }
    // The same for a track.
    let (course, tex) = crate::track::tests::track();
    let base = TrackBase { course: &course, textures: &tex, cells: &[] };
    let mut files: BTreeMap<String, Vec<u8>> = track::export_track(&base).unwrap().into_iter().collect();
    let own = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    files.insert("textures/t00.p00.png".into(), texture::png(&tint(&own)).unwrap());
    let (members, whole) = track_members(&base, &(files, BTreeSet::new()), &texture::plain).unwrap();
    assert_eq!((members.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), whole.len()), (vec!["pictures.txt"], 0));
    assert!(String::from_utf8_lossy(&members[0].1).starts_with("gtl-changes 3\nentries textures/t00.p00.png = "));
    assert_eq!(found_of_track(&base, &members).unwrap(), 0);
}

/// A true-color picture has no palette: a tint of it goes in as the whole picture, and Share is told.
#[test]
fn a_tinted_true_color_picture_is_said_to_be_whole() {
    use ovol::models::records::texture::{Pixels, Texture};
    let (mut car, mut tex) = crate::paints::tests::car();
    tex.textures.push(Texture { name: "t".into(), width: 4, height: 4, mips: false, pixels: Pixels::Rgba8((0..64).map(|i| (i * 3) | 3).collect()) });
    car.visual.body.materials.push(crate::texture::tests::material(1, 0));
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let stock: BTreeMap<String, Vec<u8>> = export_car(&base).unwrap().into_iter().collect();
    let own = texture::read_png(&stock["textures/t01.png"]).unwrap();
    let mut files = stock.clone();
    files.insert("textures/t01.png".into(), texture::png(&tint(&own)).unwrap());
    let (members, whole) = car_members(&base, &(files.clone(), BTreeSet::new()), &texture::plain).unwrap();
    assert_eq!(members.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["pictures.txt", "textures/t01.mask.png", "textures/t01.png"]);
    assert_eq!(whole, ["textures/t01.png"]);
    // (a few painted texels are the player's own: nothing to say)
    let mut few = own.clone();
    few.rgba[0..4].copy_from_slice(&[1, 2, 3, 255]);
    files.insert("textures/t01.png".into(), texture::png(&few).unwrap());
    assert_eq!(car_members(&base, &(files, BTreeSet::new()), &texture::plain).unwrap().1, Vec::<String>::new());
}

/// A picture of a new size is not put into a mod file, and a mod file that names one whole is refused.
#[test]
fn a_resized_picture_is_not_shared() {
    use ovol::models::records::texture::{Pixels, Texture};
    let (mut car, mut tex) = crate::paints::tests::car();
    tex.textures.push(Texture { name: "t".into(), width: 4, height: 4, mips: false, pixels: Pixels::Rgba8((0..64).map(|i| i * 3).collect()) });
    car.visual.body.materials.push(crate::texture::tests::material(1, 0));
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let mut files: BTreeMap<String, Vec<u8>> = export_car(&base).unwrap().into_iter().collect();
    assert!(files.contains_key("textures/t01.png"), "{:?}", files.keys());
    let own = texture::read_png(&files["textures/t01.png"]).unwrap();
    // the usual way to such a picture: the game's own, scaled up, with a change on it
    let mut big = Picture { width: 8, height: 8, rgba: Vec::new() };
    for y in 0..8 {
        for x in 0..8 {
            big.rgba.extend_from_slice(&own.rgba[((y / 2) * 4 + x / 2) * 4..][..4]);
        }
    }
    big.rgba[0..4].copy_from_slice(&[1, 2, 3, 255]);
    files.insert("textures/t01.png".into(), texture::png(&big).unwrap());
    // the folder itself is fine to install
    let mut faults = Faults::default();
    let edit = diff_car(&base, &files, &BTreeSet::new(), "", &texture::plain, &mut faults);
    assert!(faults.errors() == 0 && matches!(edit.textures[..], [TexOp::Resized(_)]), "{faults:?}");
    let why = car_members(&base, &(files, BTreeSet::new()), &texture::plain).unwrap_err();
    assert_eq!(why, "textures/t01.png has a new size. A mod file can hold only pictures of the car's own size. Change it back to 4 x 4 to share this mod.");
    let lines = format!("{HEAD}\nwhole textures/t01.png\n").into_bytes();
    let members = vec![("pictures.txt".to_string(), lines), ("textures/t01.png".to_string(), texture::png(&big).unwrap())];
    let (pack, mut faults) = parse(&write(&manifest_of(&base), &[(car.id.clone(), members)]).unwrap());
    let edit = read_car(&pack, &base, &texture::plain, &mut faults);
    assert!(edit.is_empty() && faults.0[0].text.contains("names no changed picture of this car"), "{faults:?}");
}

/// A stranger's mod file: limits hold as in a folder, a patch may hold only what its mask says, and no bytes
/// stop the game.
#[test]
fn a_strangers_mod_file_passes_the_folders_checks() {
    let (car, tex) = crate::paints::tests::car();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let m = manifest_of(&base);
    let read = |members: Vec<(String, Vec<u8>)>| {
        let (pack, mut faults) = parse(&write(&m, &[(car.id.clone(), members)]).unwrap());
        let edit = read_car(&pack, &base, &texture::plain, &mut faults);
        (edit, faults)
    };
    let lines = |t: &str| format!("{HEAD}\n{t}\n").into_bytes();
    let (edit, faults) = read(vec![("specs.txt".into(), lines("val car.spec.body.mass_kg = 1700"))]);
    assert_eq!((faults.errors(), edit.fields.len()), (0, 1), "{faults:?}");
    // a value outside the limits a folder has
    let (_, faults) = read(vec![("specs.txt".into(), lines("val car.spec.body.mass_kg = 1e30"))]);
    assert!(faults.stops() && faults.0[0].file == "cars/gt2-test/specs.txt", "{faults:?}");
    // (the line is of a file built in memory: its number is in no file the player has, the field's name is)
    assert_eq!(faults.0[0].text, "car.spec.body.mass_kg = 1e30 is over 5000 (kg).");
    let (_, faults) = read(vec![("specs.txt".into(), lines("val car.spec.body.mass_kg = heavy"))]);
    assert_eq!(faults.0[0].text, "car.spec.body.mass_kg: 'heavy' is not a number.");
    let (_, faults) = read(vec![("paints.txt".into(), lines("val paint.0.chip = blue"))]);
    assert_eq!(faults.0[0].text, "paint.0.chip: 'blue' is not a color. Write it like ff7a1a.");
    let (_, faults) = read(vec![("specs.txt".into(), lines("val car.spec.body.mass_kg = NaN"))]);
    assert!(faults.stops(), "{faults:?}");
    let (_, faults) = read(vec![("specs.txt".into(), lines("val no.such.line = 1"))]);
    assert!(faults.0[0].text.contains("do not fit the installed car"), "{faults:?}");
    let (_, faults) = read(vec![("specs.txt".into(), vec![0xff, 0xfe])]);
    assert!(faults.0[0].text.contains("not plain text"), "{faults:?}");
    // a patch with a texel its mask does not name, one that does not fit, one without its mask
    let full = texture::png(&Picture { width: 2, height: 2, rgba: vec![9; 16] }).unwrap();
    let clear = texture::png(&Picture { width: 2, height: 2, rgba: vec![0; 16] }).unwrap();
    let white = texture::png(&Picture { width: 2, height: 2, rgba: vec![255; 16] }).unwrap();
    let patch = |at: &str, texels: &[u8], mask: Option<&[u8]>| {
        let mut v = vec![
            ("pictures.txt".to_string(), lines(&format!("patch textures/t00.p00.png = {at}"))),
            ("textures/t00.p00.png".to_string(), texels.to_vec()),
        ];
        v.extend(mask.map(|m| ("textures/t00.p00.mask.png".to_string(), m.to_vec())));
        read(v)
    };
    let (edit, faults) = patch("1 1", &full, Some(&white));
    assert_eq!((faults.errors(), edit.textures.len()), (0, 1), "{faults:?}");
    assert!(patch("1 1", &full, Some(&clear)).1.0[0].text.contains("more than its mask"));
    assert!(patch("7 3", &full, Some(&white)).1.0[0].text.contains("does not fit"));
    assert!(patch("1 1", &full, None).1.0[0].text.contains("mask is not in the mod file"));
    assert!(patch("1 1", b"GIF89a", Some(&white)).1.0[0].text.contains("not a PNG"));
    assert!(patch("x y", &full, Some(&white)).1.stops());
    // bytes that are no mod file, and a good one cut anywhere or with any byte turned
    assert!(parse(b"hello").1.stops() && parse(&[]).1.stops());
    let good = write(&m, &[(car.id.clone(), vec![("specs.txt".into(), lines("val car.spec.body.mass_kg = 1700"))])]).unwrap();
    for n in 0..good.len() {
        let mut bad = good.clone();
        bad[n] ^= 0x55;
        for bytes in [&good[..n], &bad[..]] {
            let (pack, mut faults) = parse(bytes);
            if !faults.stops() {
                read_car(&pack, &base, &texture::plain, &mut faults);
            }
        }
    }
    // a file that is none
    let dir = std::env::temp_dir().join(format!("gtl-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(open(&dir).1.0[0].text.contains("not a mod file") && open(&dir.join("x.gtmod")).1.0[0].text.contains("not there"));
    std::fs::write(dir.join("x.gtmod"), &good).unwrap();
    assert_eq!(manifest(&dir.join("x.gtmod")), (m.clone(), Faults::default()));
    assert!(manifest(&dir).1.stops() && manifest(&dir.join("none.gtmod")).1.stops());
    assert!(!open(&dir.join("x.gtmod")).1.stops() && is_pack(&dir.join("x.GTMOD")) && check_name(&dir.join("x.gtmod")) == "x.check.txt");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A track's mod file: the changed values and texels only, nothing of the track, and the folder's Edit on
/// the other player's install; what does not fit is said.
#[test]
fn a_tracks_mod_file() {
    let (course, tex) = crate::track::tests::track();
    let base = TrackBase { course: &course, textures: &tex, cells: &[] };
    let stock: BTreeMap<String, Vec<u8>> = track::export_track(&base).unwrap().into_iter().collect();
    let all: BTreeSet<String> = stock.keys().cloned().collect();
    assert_eq!(track_members(&base, &(stock.clone(), all), &texture::plain).unwrap().0, []);
    assert_eq!(track_members(&base, &(stock.clone(), BTreeSet::new()), &texture::plain).unwrap().0, []);
    let mut files = stock.clone();
    let t = String::from_utf8(stock["track.txt"].clone()).unwrap();
    files.insert("track.txt".into(), t.replace("course.exposure = 1 ", "course.exposure = 2.5   # brighter ").replace("Test Ring #1", "My Ring #1").into_bytes());
    let mut pic = texture::read_png(&files["textures/t00.p00.png"]).unwrap();
    pic.rgba[4..8].copy_from_slice(&[1, 2, 3, 255]);
    files.insert("textures/t00.p00.png".into(), texture::png(&pic).unwrap());
    let mut faults = Faults::default();
    let edit = diff_track(&base, &files, &BTreeSet::new(), "", &texture::plain, &mut faults);
    assert_eq!((faults.errors(), edit.fields.len(), edit.textures.len()), (0, 2, 1), "{faults:?}");
    let members = track_members(&base, &(files.clone(), BTreeSet::new()), &texture::plain).unwrap().0;
    let names: Vec<&str> = members.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(names, ["pictures.txt", "textures/t00.p00.mask.png", "textures/t00.p00.png", "track.txt"]);
    assert_eq!(String::from_utf8_lossy(&members[3].1), "gtl-changes 3\nitems name.en-US = My = =\nval course.exposure = 2.5\n");
    assert_eq!((found_of_track(&base, &members).unwrap(), text_found_of_track(&base, &members)), (0, 0));
    let whole: Vec<(String, Vec<u8>)> = stock.clone().into_iter().collect();
    assert!(found_of_track(&base, &whole).unwrap() > 0 && text_found_of_track(&base, &whole) > 0);
    // the file, as the other player's game reads it
    let m = Manifest {
        name: "Mine".into(),
        tag: "mine".into(),
        game: "gt4".into(),
        folder_id: "0123456789abcdef".into(),
        items: vec![(ItemKind::Track, course.id.clone())],
        bases: folder::track_identity(&base).unwrap().into_iter().map(|(p, h)| (course.id.clone(), p, h)).collect(),
        ..Manifest::default()
    };
    let (pack, faults) = parse(&write_items(&m, &[(ItemKind::Track, course.id.clone(), members.clone())]).unwrap());
    assert_eq!(faults, Faults::default());
    let mut faults = Faults::default();
    assert_eq!((read_track(&pack, &base, &texture::plain, &mut faults), faults.errors()), (edit, 0), "{faults:?}");
    // another version of the track, a value past its range, a member that is not the track's
    let mut other = course.clone();
    other.exposure = Some(1.5);
    let mut faults = Faults::default();
    assert!(read_track(&pack, &TrackBase { course: &other, ..base }, &texture::plain, &mut faults).is_empty());
    assert_eq!(faults.0[0].text, "this mod was made from another version of gt4-test. It needs the same release of Gran Turismo 4. Ask its maker.");
    let read = |members: Vec<(String, Vec<u8>)>| {
        let (pack, mut faults) = parse(&write_items(&m, &[(ItemKind::Track, course.id.clone(), members)]).unwrap());
        let edit = read_track(&pack, &base, &texture::plain, &mut faults);
        (edit, faults)
    };
    let (_, faults) = read(vec![("track.txt".into(), format!("{HEAD}\nval course.exposure = 400\n").into_bytes())]);
    assert_eq!(faults.0[0].text, "course.exposure: 400 is over 4.");
    let (_, faults) = read(vec![("track.txt".into(), format!("{HEAD}\nset course.length_m = 5\n").into_bytes())]);
    assert!(faults.0[0].text.contains("no such line"), "{faults:?}");
    let (_, faults) = read(vec![("specs.txt".into(), format!("{HEAD}\nval course.exposure = 2\n").into_bytes())]);
    assert!(faults.0.iter().any(|f| f.text.contains("not part of a mod file")), "{faults:?}");
    let (_, faults) = read(vec![("textures/t00.p02.png".into(), stock["textures/t00.p02.png"].clone())]);
    assert!(faults.0.iter().any(|f| f.text.contains("not part of this track's changes")), "{faults:?}");
}
