use super::*;

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("assets-insert-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The repository's insert folder copied to `dir`, then `file` written as `text`.
fn with(dir: &Path, file: &str, text: &str) -> Result<Decided, String> {
    for f in FILES {
        std::fs::copy(crate::repository().join(FOLDER).join(f), dir.join(f)).unwrap();
    }
    std::fs::write(dir.join(file), text).unwrap();
    read(dir)
}

/// The repository's files read; a few facts as written, each with its line as the mark.
#[test]
fn the_repositorys_files_read() {
    let d = read(&crate::repository().join(FOLDER)).unwrap();
    let nissan = d.makers.makers.iter().find(|m| m.id == "nissan").unwrap();
    assert_eq!((nissan.gt1.as_deref(), nissan.gt2, nissan.gt4), (Some("n"), Some(23), Some(26)));
    assert!(d.makers.makers.windows(2).all(|w| w[0].id < w[1].id), "sorted by id");
    let gt4 = d.inserts("gt4").unwrap();
    let e = gt4.get("gt4-mazd0014", Field::DataFrom).unwrap();
    assert_eq!(e.value, "gt4-mazd0059");
    let text = std::fs::read_to_string(crate::repository().join("insert/gt4.yaml")).unwrap();
    assert_eq!(text.lines().nth(e.line - 1), Some("  gt4-mazd0014: gt4-mazd0059"));
    assert_eq!(gt4.mark(e), format!("assets/insert/gt4.yaml:{}", e.line));
    assert_eq!(d.spellings("gt4"), [("alpine".to_string(), "alpine".to_string())]);
    assert_eq!(d.spellings("gt2").len(), 37);
    assert_eq!(d.editions().maker_of("gt2-fw21r~aspec"), Some("williams"));
    assert!(d.editions_makers.makers.iter().any(|m| m.id == "williams"));
}

/// What a file may not hold: each an error naming the file and the line.
#[test]
fn what_it_refuses() {
    let dir = scratch("refuse");
    let base = std::fs::read_to_string(crate::repository().join("insert/gt4.yaml")).unwrap();
    let makers = std::fs::read_to_string(crate::repository().join("insert/makers.yaml")).unwrap();
    let cases: [(&str, String, &str); 16] = [
        ("gt2.yaml", "version: 2\n".into(), "gt2.yaml:1:10: version 2"),
        ("gt2.yaml", "version: 1\nlayouts: {}\n".into(), "gt2.yaml:2"),
        ("gt3.yaml", "version: 1\nmaker_spellings: {}\n".into(), "gt3.yaml:2"),
        ("gt2.yaml", "version: 1\nmakers:\n  gt2-x: nobody\n".into(), "gt2.yaml:3:10: gt2-x: no maker nobody"),
        ("gt2.yaml", "version: 1\nmakers:\n  gt3-x: nissan\n".into(), "gt2.yaml:3:10: `gt3-x`: not a gt2 content ID"),
        ("gt2.yaml", "version: 1\nmakers:\n  gt2-x: nissan\n  gt2-x: honda\n".into(), "gt2.yaml:4"),
        ("gt2.yaml", "version: 1\nnotes:\n  gt2-x: \"\"\n".into(), "gt2.yaml:3:10: gt2-x note: empty"),
        ("gt2.yaml", "version: 1\nnotes:\n  gt2-x: ~\n".into(), "gt2.yaml:3"),
        ("gt2.yaml", "version: 1\nmaker_spellings:\n  Mazda: mazda\n".into(), "gt2.yaml:3:10: `Mazda`: maker"),
        ("gt4.yaml", base.replace("gt4-hond0020: gt4-acra0013", "gt4-hond0020: gt4-hond0020"), "names itself"),
        ("gt3.yaml", "version: 1\nlayouts:\n  gt3-x: loop\n".into(), "gt3.yaml:3"),
        ("makers.yaml", makers.replace("    country: gb\n    gt4: 72", "    country: GB\n    gt4: 72"), "country `GB`"),
        ("makers.yaml", makers.replace("    gt4: 72", "    gt4: 720"), "makers.yaml:"),
        ("makers.yaml", makers.replace("    gt4: 72", "    gt4: 2"), "acura gt4 = 2 already names ac"),
        ("makers.yaml", makers.replace("  - id: acura\n", "  - id: ac\n"), "maker ac again"),
        ("editions.yaml", "version: 1\nmakers:\n  gt2-x~a: nobody\n".into(), "editions.yaml:3:12: gt2-x~a: no maker"),
    ];
    for (file, text, want) in cases {
        let e = with(&dir, file, &text).err().unwrap_or_else(|| panic!("{file}: {text}"));
        assert!(e.contains(want), "{file}: want {want}, got {e}");
    }
    let e = with(&dir, "makers.yaml", &makers.replace("    gt4: 72\n", "    gt4: 72\n    tag: x\n")).unwrap_err();
    assert!(e.contains("makers.yaml:") && e.contains("tag"), "{e}");
    let e = with(&dir, "editions.yaml", "version: 1\nnew_makers:\n  - id: nissan\n    name: N\n    kind: maker\n")
        .unwrap_err();
    assert!(e.contains("maker nissan again"), "{e}");
    std::fs::write(dir.join("gt5.yaml"), "version: 1\n").unwrap();
    assert!(read(&dir).unwrap_err().contains("not a file the build knows"));
    let _ = std::fs::remove_dir_all(&dir);
}
