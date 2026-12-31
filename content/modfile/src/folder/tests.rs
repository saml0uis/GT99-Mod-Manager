use super::*;
use crate::edit::apply_car;
use crate::texture;

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("gtl-modfile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// What a stranger's folder, or a player's own habits, must not do: the reason a mod.txt cannot be read is
/// kept, files that are not the mod's are not opened, an export never writes over or through what it did not
/// write, and one that stopped partway leaves nothing in the way.
#[test]
fn a_folder_is_read_and_written_with_care() {
    let (mut car, tex) = crate::paints::tests::car();
    car.id = "gt2-test".into();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let dir = temp("care");
    // A stale part folder of an export that stopped: the next one goes through, and leaves none.
    let part = dir.with_file_name(format!(".{}.part", dir.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(part.join("cars/gt2-test")).unwrap();
    std::fs::write(part.join("cars/gt2-test/specs.txt"), b"half").unwrap();
    write_car(&dir, "Blue Test", "gt2", "build 1", &base).unwrap();
    assert!(!part.exists() && manifest(&dir).0.folder_id.len() == 16);
    // A big stray file is named and not read; its bytes are not text.
    std::fs::write(dir.join("cars/gt2-test/video.bin"), vec![0xFFu8; 1 << 16]).unwrap();
    let (m, _) = manifest(&dir);
    let mut f = Faults::default();
    let edit = read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert!(edit.is_empty() && f.errors() == 0 && f.0.len() == 1 && f.0[0].text.contains("not used"), "{f:?}");
    std::fs::remove_file(dir.join("cars/gt2-test/video.bin")).unwrap();
    // A text file over the text limit is refused by its size, before it is read.
    let specs = dir.join("cars/gt2-test/specs.txt");
    let own = std::fs::read(&specs).unwrap();
    std::fs::write(&specs, vec![b'#'; (names::MAX_TEXT + 1) as usize]).unwrap();
    let mut f = Faults::default();
    read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert!(f.errors() == 1 && f.0[0].text.contains("The most is 4 MB"), "{f:?}");
    std::fs::write(&specs, &own).unwrap();
    // A file in the way that Export does not list (its lines were taken out of mod.txt) is not written over.
    let mut cut = m.clone();
    cut.items = vec![(ItemKind::Car, "gt2-other".into())];
    cut.files.clear();
    cut.bases.clear();
    std::fs::write(dir.join(manifest::FILE), cut.print()).unwrap();
    std::fs::write(&specs, String::from_utf8(own.clone()).unwrap().replace("mass_kg = 1560", "mass_kg = 1500")).unwrap();
    let e = write_car(&dir, "x", "gt2", "b", &base).unwrap_err();
    assert!(e.contains("has changes (cars/gt2-test/specs.txt)"), "{e}");
    assert!(std::fs::read_to_string(&specs).unwrap().contains("mass_kg = 1500"));
    // The same file as the export would write it (an export that stopped partway): it goes on.
    std::fs::write(&specs, &own).unwrap();
    write_car(&dir, "x", "gt2", "b", &base).unwrap();
    // A mod.txt that is there and is not plain text says so, not "not a mod".
    let text = std::fs::read(dir.join(manifest::FILE)).unwrap();
    std::fs::write(dir.join(manifest::FILE), [&text[..], &[0xE9, 0xFF][..]].concat()).unwrap();
    let (_, f) = manifest(&dir);
    assert!(f.0[0].text.contains("not plain text (UTF-8)"), "{f:?}");
    assert!(manifest(&temp("none")).1.0[0].text.contains("not a mod"));
    std::fs::write(dir.join(manifest::FILE), &text).unwrap();
    // The pictures folder as a link to another place: nothing is written through it.
    #[cfg(unix)]
    {
        let away = temp("away");
        std::fs::create_dir_all(&away).unwrap();
        let pics = dir.join("cars/gt2-test/textures");
        for e in std::fs::read_dir(&pics).unwrap() {
            let e = e.unwrap();
            std::fs::write(away.join(e.file_name()), b"painted").unwrap();
        }
        std::fs::remove_dir_all(&pics).unwrap();
        std::os::unix::fs::symlink(&away, &pics).unwrap();
        let e = write_car(&dir, "x", "gt2", "b", &base).unwrap_err();
        assert!(e.contains("has changes"), "{e}");
        for e in std::fs::read_dir(&away).unwrap() {
            assert_eq!(std::fs::read(e.unwrap().path()).unwrap(), b"painted");
        }
        assert!(write(&dir, "cars/gt2-test/textures/new.png", b"x").unwrap_err().contains("is a link"));
        std::fs::remove_dir_all(&away).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_car_is_written_read_back_unchanged_and_then_edited() {
    let (mut car, tex) = crate::paints::tests::car();
    car.id = "gt2-test".into();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let dir = temp("write");
    let n = write_car(&dir, "Blue Test", "gt2", "build 1", &base).unwrap();
    assert_eq!(n, 4);
    let (m, faults) = manifest(&dir);
    assert_eq!(faults, Faults::default());
    assert_eq!((m.name.as_str(), m.items.len(), m.files.len()), ("Blue Test", 1, 4));
    // The tag holds the folder's own mark: the same car exported by another player (another folder) is
    // another tag, so the two mod files install side by side.
    assert_eq!(m.tag, manifest::tag_of("Blue Test", &m.folder_id));
    let twin = temp("write-twin");
    write_car(&twin, "Blue Test", "gt2", "build 1", &base).unwrap();
    let other = manifest(&twin).0;
    assert!(other.tag != m.tag && other.folder_id != m.folder_id && other.tag.starts_with("bluetest") && manifest::tag_ok(&other.tag), "{} {}", m.tag, other.tag);
    std::fs::remove_dir_all(&twin).unwrap();
    // Untouched: an empty Edit, nothing parsed.
    let mut f = Faults::default();
    let edit = read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert_eq!((f, edit.is_empty()), (Faults::default(), true));
    // Exported again into itself: fine while nothing was changed.
    write_car(&dir, "ignored", "gt2", "build 2", &base).unwrap();
    assert_eq!(manifest(&dir).0.name, "Blue Test");
    // One line edited, a stray Blender file beside it.
    let specs = dir.join("cars/gt2-test/specs.txt");
    let t = std::fs::read_to_string(&specs).unwrap();
    std::fs::write(&specs, t.replace("car.spec.body.mass_kg = 1560", "car.spec.body.mass_kg = 1500")).unwrap();
    std::fs::write(dir.join("cars/gt2-test/work.blend"), b"x").unwrap();
    let (m, _) = manifest(&dir);
    let mut f = Faults::default();
    let edit = read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert_eq!(f, Faults::default());
    assert_eq!(edit.fields.len(), 1);
    assert_eq!(apply_car(&base, &edit, &texture::plain).unwrap().car.spec.body.mass_kg, Some(1500.0));
    // A folder with changes is not exported over.
    let e = write_car(&dir, "x", "gt2", "b", &base).unwrap_err();
    assert!(e.contains("has changes"), "{e}");
    // Another version of the base: E3. A missing file: E4.
    let mut other = car.clone();
    other.spec.body.mass_kg = Some(1.0);
    let mut f = Faults::default();
    read_car(&dir, &m, &CarBase { car: &other, textures: &tex, rows: None }, &texture::plain, &mut f);
    assert!(f.0[0].text.contains("another version"), "{f:?}");
    std::fs::remove_file(dir.join("cars/gt2-test/paints.txt")).unwrap();
    let mut f = Faults::default();
    read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert!(f.0.iter().any(|x| x.file == "cars/gt2-test/paints.txt" && x.text.contains("missing")), "{f:?}");
    write_check(&dir, &f).unwrap();
    assert!(check_line(&dir, &f).starts_with("1 problem. See MODS/"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_refused_at_export() {
    let (mut car, tex) = crate::paints::tests::car();
    let dir = temp("refuse");
    car.id = "gt2-test~aspec".into();
    let e = write_car(&dir, "A", "gt2", "", &CarBase { car: &car, textures: &tex, rows: None }).unwrap_err();
    assert!(e.contains("belongs to a mod"));
    car.id = "gt4-test".into();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    assert!(write_car(&dir, "A", "gt2", "", &base).is_err());
    assert!(write_car(&dir, "A name that is much too long for a label", "gt4", "", &base).is_err());
    write_car(&dir, "A", "gt4", "", &base).unwrap();
    car.id = "gt2-test".into();
    let e = write_car(&dir, "A", "gt2", "", &CarBase { car: &car, textures: &tex, rows: None }).unwrap_err();
    assert!(e.contains("second mod"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn an_untouched_folder_gets_its_own_line() {
    let folder = Path::new("MODS/gt2-nr34n");
    let mut f = Faults::default();
    f.warning("a", "b");
    assert_eq!(check_line(folder, &f), "No problems.");
    f.error(manifest::FILE, NOTHING_CHANGED);
    assert_eq!(check_line(folder, &f), "Nothing is changed yet. Edit the files in MODS/gt2-nr34n.");
    f.error("a", "c");
    assert_eq!(check_line(folder, &f), "2 problems. See MODS/gt2-nr34n/check.txt.");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_folder_is_refused() {
    let (mut car, tex) = crate::paints::tests::car();
    car.id = "gt2-test".into();
    let base = CarBase { car: &car, textures: &tex, rows: None };
    let dir = temp("link");
    write_car(&dir, "A", "gt2", "", &base).unwrap();
    let specs = dir.join("cars/gt2-test/specs.txt");
    std::fs::remove_file(&specs).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", &specs).unwrap();
    let (m, _) = manifest(&dir);
    let mut f = Faults::default();
    let edit = read_car(&dir, &m, &base, &texture::plain, &mut f);
    assert!(edit.is_empty() && f.stops(), "{f:?}");
    assert!(f.0[0].text.contains("link"), "{f:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A track goes into a mod folder and comes back as a car does: untouched it is no edit, a changed line is
/// that edit, a car and a track share one mod, and another version of the track is refused.
#[test]
fn a_track_is_written_and_read_back() {
    let (course, tex) = crate::track::tests::track();
    let base = TrackBase { course: &course, textures: &tex, cells: &[] };
    let dir = temp("track");
    assert_eq!(write_track(&dir, "My Ring", "gt4", "build 1", &base).unwrap(), 3);
    let (m, faults) = manifest(&dir);
    assert_eq!(faults, Faults::default());
    assert_eq!((m.items.as_slice(), m.files.len(), m.bases.len()), (&[(ItemKind::Track, "gt4-test".to_string())][..], 3, 2));
    assert!(m.files.iter().all(|f| f.0.starts_with("tracks/gt4-test/")) && m.tag == manifest::tag_of("My Ring", &m.folder_id));
    let mut f = Faults::default();
    assert!(read_track(&dir, &m, &base, &texture::plain, &mut f).is_empty() && f == Faults::default(), "{f:?}");
    let file = dir.join("tracks/gt4-test/track.txt");
    let t = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, t.replace("course.time = day", "course.time = dusk")).unwrap();
    std::fs::write(dir.join("tracks/gt4-test/notes.txt"), b"x").unwrap();
    let mut f = Faults::default();
    let edit = read_track(&dir, &m, &base, &texture::plain, &mut f);
    assert_eq!((f.errors(), edit.fields.len(), edit.textures.len()), (0, 1, 0), "{f:?}");
    assert!(f.0.iter().any(|x| x.file.ends_with("notes.txt") && x.text.contains("not used")), "{f:?}");
    // a changed folder is not exported over; a track of another game or of a mod is not written
    assert!(write_track(&dir, "x", "gt4", "b", &base).unwrap_err().contains("has changes"));
    assert!(write_track(&temp("track-2"), "x", "gt2", "b", &base).unwrap_err().contains("is not a track of Gran Turismo 2"));
    let mut of_mod = course.clone();
    of_mod.id = "gt4-test~mine".into();
    let e = write_track(&temp("track-3"), "x", "gt4", "b", &TrackBase { course: &of_mod, ..base }).unwrap_err();
    assert!(e.starts_with("This track belongs to a mod"), "{e}");
    // another version of the track
    let mut other = course.clone();
    other.length_m = Some(2001.0);
    let mut f = Faults::default();
    let none = read_track(&dir, &m, &TrackBase { course: &other, ..base }, &texture::plain, &mut f);
    assert!(none.is_empty() && f.0[0].text.contains("another version of gt4-test. Export it again"), "{f:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
