use super::*;

#[test]
fn two_names_are_two_tags() {
    assert_eq!(tag_from("Blue Test"), "bluetest");
    let (a, b) = (tag_from("Lancer Evolution III GSR"), tag_from("Lancer Evolution IV GSR"));
    assert!(a != b && a.starts_with("lancerevol") && a.len() == MAX_TAG && tag_ok(&a) && tag_ok(&b), "{a} {b}");
    let (c, d) = (tag_from("スカイライン"), tag_from("シルビア"));
    assert!(c != d && c.starts_with("mod") && tag_ok(&c) && tag_ok(&d), "{c} {d}");
    assert!(tag_ok(&tag_from("300ZX")) && tag_from("300ZX") == "m300zx");
    // Two cars of one name: the car's ID is in the hash.
    let (e, f) = (tag_of("Skyline GT-R", "gt2-nr34n"), tag_of("Skyline GT-R", "gt2-nr34r"));
    assert!(e != f && e.starts_with("skylinegtr") && tag_ok(&e), "{e} {f}");
}

fn sample() -> Manifest {
    Manifest {
        name: "Blue Skyline".into(),
        tag: "blueskyline".into(),
        game: "gt2".into(),
        made_with: "0.1.0".into(),
        folder_id: "0123456789abcdef".into(),
        items: vec![(ItemKind::Car, "gt2-nr34n".into()), (ItemKind::Track, "gt2-tsukuba".into())],
        lods_first: true,
        bases: vec![("gt2-nr34n".into(), "spec".into(), "ab".repeat(32))],
        files: vec![("cars/gt2-nr34n/textures/t00.p00.png".into(), "0f".repeat(32))],
    }
}

#[test]
fn prints_and_parses() {
    let m = sample();
    let (back, faults) = Manifest::parse(&m.print());
    assert_eq!(faults, Faults::default());
    assert_eq!(back, m);
    assert_eq!(back.file_hash("cars/gt2-nr34n/textures/t00.p00.png"), Some("0f".repeat(32).as_str()));
    assert_eq!(back.base_parts("gt2-nr34n").count(), 1);
}

#[test]
fn tags_and_names() {
    assert_eq!(tag_from("Blue Skyline"), "blueskyline");
    let long = tag_from("99 Problems, but a tag is not one");
    assert!(long.starts_with("m99problem") && long.len() == MAX_TAG, "{long}");
    assert!(tag_from("!!!").starts_with("mod") && tag_from("!!!").len() == 9 && tag_from("!!!") != tag_from("???"));
    for n in ["Blue Skyline", "99", "", "Ünïcödé", &"x".repeat(80)] {
        assert!(tag_ok(&tag_from(n)), "{n}");
    }
    assert!(!tag_ok("blue-skyline") && !tag_ok("Blue") && !tag_ok("") && !tag_ok("9a"));
    // names Windows keeps for devices are no tags, and a mod named like one gets a tag with its hash
    for word in ["con", "nul", "aux", "prn", "com1", "lpt9"] {
        assert!(!tag_ok(word), "{word}");
    }
    let aux = tag_from("Aux");
    assert!(aux.starts_with("aux") && aux.len() == 9 && tag_ok(&aux) && tag_ok("console") && tag_ok("com10"), "{aux}");
    assert!(name_fault("Blue Skyline").is_none());
    assert!(name_fault("Blue Skyline Nismo Special Edition").unwrap().contains("too long"));
    assert!(name_fault("a\u{7}b").is_some());
    assert_eq!(game_of("gt4-niss0034"), Some("gt4"));
    assert_eq!(game_of("gt40-x"), None);
}

fn errors(text: &str) -> Vec<String> {
    Manifest::parse(text).1.0.into_iter().map(|f| f.text).collect()
}

#[test]
fn faults_are_lines_a_player_reads() {
    assert_eq!(errors("hello"), ["this folder is not a mod. Export a car or track first."]);
    assert_eq!(errors(""), ["this folder is not a mod. Export a car or track first."]);
    let base = "gtl-mod 1\nname = A\ntag = a\ngame = gt2\nid = 0123456789abcdef\n";
    // no id line: an install could not tell this mod from another of its tag
    let e = errors("gtl-mod 1\nname = A\ntag = a\ngame = gt2\nitem = car gt2-nr34n\n");
    assert_eq!(e, ["the id line is missing. Put it back as Export wrote it, or export again."]);
    // a tag Windows keeps for a device
    let e = errors(&format!("{}item = car gt2-nr34n\n", base.replace("tag = a", "tag = nul")));
    assert!(e.len() == 1 && e[0].contains("Windows keeps"), "{e:?}");
    assert_eq!(errors(base), ["the mod has no car or track. Export one into it."]);
    let e = errors(&format!("{base}item = car gt2-nr34n\nitem = track gt4-tsukuba\n"));
    assert_eq!(
        e,
        ["gt4-tsukuba is a Gran Turismo 4 track and this mod is for Gran Turismo 2. Make a second mod for it."]
    );
    let e = errors(&format!("{base}item = car gt2-nr34n~aspec\n"));
    assert!(e[0].contains("belongs to a mod"), "{e:?}");
    let e = errors("gtl-mod 1\nname = Blue Skyline Nismo Special Edition\ntag = a-b\ngame = gt9\nid = 0123456789abcdef\nitem = car gt2-x\n");
    assert_eq!(e.len(), 3, "{e:?}");
    let e = errors(&format!("{base}item = car gt2-x\nfile ../../x = {}\nbase gt2-x spec = zz\nname = B\n", "0".repeat(64)));
    assert_eq!(e.len(), 3, "{e:?}");
    let e = errors(&format!("{base}item = car ../../etc\nitem = plane gt2-x\nwhat\n"));
    assert_eq!(e.len(), 3, "{e:?}");
    // A hostile file: long lines and control characters come back short and clean.
    let e = errors(&format!("gtl-mod 1\nname = A\ntag = {}\ngame = gt2\nid = 0123456789abcdef\nitem = car gt2-x\n", "\u{1b}[31m".repeat(1000)));
    assert!(e[0].len() < 300 && !e[0].contains('\u{1b}'), "{e:?}");
}
