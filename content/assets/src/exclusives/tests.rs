use super::*;

const ONE: &str = r#"version: 1
lines:
  - key: "R34"
    dealer: nissan
    name: "Skyline GT-R (R34)"
    cars: [gt2-n24rn]
    parts:
      - name: "A"
        kind: turbo
        stage: 4
        license: "IA"
        price: [1, 2]
        mods: [{ key: "G", effect: boost, range: [900, 1000] }]
      - { name: "B", kind: lsd, stage: 4, license: "A", price: [3, 3], mods: [] }
      - { name: "C", kind: brakes, stage: 2, license: "B", price: [4, 5], mods: [] }
"#;

#[test]
fn reads_a_line() {
    let lines = from_str("x.yaml", ONE).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].key.as_str(), lines[0].dealer.as_str()), ("R34", "nissan"));
    assert_eq!(lines[0].cars, ["gt2-n24rn"]);
    let turbo = &lines[0].parts[0];
    assert_eq!((turbo.kind.as_str(), turbo.stage, turbo.license.as_str(), turbo.price), ("turbo", 4, "IA", (1, 2)));
    assert_eq!(turbo.mods, [Mod { key: 'G', effect: "boost".into(), range: (900, 1000) }]);
}

#[test]
fn a_mistake_is_an_error_with_its_line() {
    let bad = |from: &str, to: &str| from_str("x.yaml", &ONE.replace(from, to)).unwrap_err();
    assert!(bad("version: 1", "version: 2").starts_with("x.yaml:1:"));
    assert!(bad("key: \"R34\"", "key: \"r34\"").contains("x.yaml:3:"));
    assert!(bad("effect: boost", "effect: bost").contains("not an effect"));
    assert!(bad("license: \"B\"", "license: \"S\"").contains("x.yaml:15:"));
    assert!(bad("kind: lsd", "kind: turbo").contains("a second turbo"));
    assert!(bad("price: [1, 2]", "price: [2, 1]").contains("lowest"));
    assert!(bad("name: \"Skyline GT-R (R34)\"", "name: \"x\"\n    maker: y").contains("x.yaml:6:"));
    let fourth = "    parts:\n      - { name: \"D\", kind: clutch, stage: 1, license: \"B\", price: [1, 1], \
                  mods: [] }\n";
    assert!(bad("    parts:\n", fourth).contains("4 parts"));
}

#[test]
fn the_repository_file_reads() {
    let lines = read(&crate::repository().join(FOLDER)).unwrap();
    assert!(lines.iter().all(|l| l.parts.len() == PARTS));
}
