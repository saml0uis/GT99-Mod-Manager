use super::*;

#[test]
fn names() {
    for ok in ["mod.txt", "cars/gt2-nr34n/car.glb", "cars/gt2-nr34n/textures/t00.p00.png", "My Mod/a b.txt"] {
        assert!(name_ok(ok).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "/etc/passwd",
        "../x",
        "a/../../x",
        "a//b",
        "C:/x",
        "a\\b",
        "a/./b",
        "a/b.",
        "a/ b",
        "a\u{0}b",
        "nul\n",
        "nul",
        "cars/Aux.txt",
        "COM1.gtmod.part",
        "a/lpt9/b",
    ] {
        assert!(name_ok(bad).is_err(), "{bad:?}");
    }
    assert_eq!(safe("Skyline GT-R V-spec (R34) '99"), "Skyline GT-R V-spec (R34) '99");
    assert_eq!(safe("../../etc"), "etc");
    assert_eq!(safe("a/b\\c:d"), "a b c d");
    assert_eq!(safe("///"), "mod");
    assert_eq!(safe("Aux"), "mod Aux");
    assert!(reserved("NUL.txt") && reserved("com5") && !reserved("com0") && !reserved("console") && !reserved("com10"));
    assert!(name_ok("cars/gt2-con/console.txt").is_ok());
    assert!(safe(&"x".repeat(500)).len() <= 60);
    assert!(name_ok(&safe("  .hidden.. ")).is_ok());
}

#[test]
fn reads_stay_inside_and_are_capped() {
    let dir = std::env::temp_dir().join(format!("modfile-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in/sub")).unwrap();
    std::fs::write(dir.join("secret.txt"), b"secret").unwrap();
    std::fs::write(dir.join("in/sub/a.txt"), b"\xef\xbb\xbfhello").unwrap();
    std::fs::write(dir.join("in/big.bin"), vec![0u8; 100]).unwrap();
    let root = dir.join("in");
    assert_eq!(read_text(&root, "sub/a.txt").unwrap(), "hello");
    assert!(read(&root, "../secret.txt", 100).is_err());
    assert!(read(&root, "sub/../../secret.txt", 100).is_err());
    assert!(read(&root, "none.txt", 100).unwrap_err().text.contains("missing"));
    assert!(read(&root, "big.bin", 99).unwrap_err().text.contains("most"));
    assert!(read(&root, "sub", 99).is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("secret.txt"), root.join("link.txt")).unwrap();
        assert!(read(&root, "link.txt", 100).unwrap_err().text.contains("link"));
        assert!(list(&root).is_err());
        std::fs::remove_file(root.join("link.txt")).unwrap();
    }
    assert_eq!(list(&root).unwrap(), ["big.bin", "sub/a.txt"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
