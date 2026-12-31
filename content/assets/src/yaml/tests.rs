use super::*;
use serde::Deserialize;

/// A schema like the ones the game's folders will have: a struct with a list of structs and an enum.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct League {
    name: String,
    level: Level,
    open: bool,
    events: Vec<Event>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Level {
    Open,
    Amateur,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    laps: u8,
    prize: Option<u32>,
}

/// One text field, for the scalars YAML 1.1 would guess.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Text {
    text: String,
}

/// One field of each other kind.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Typed {
    flag: Option<bool>,
    count: Option<u32>,
    ratio: Option<f32>,
    note: Option<String>,
}

const GOOD: &str = "\
# The Open League.
name: Open
level: open
open: true
events:
  - id: \"010\"
    laps: 3
    prize: 5000
  - id: sunday-cup
    laps: 2
";

fn bad<T: DeserializeOwned + fmt::Debug>(text: &str) -> Error {
    match from_str::<T>("leagues/open.yaml", text) {
        Ok(v) => panic!("read as {v:?}"),
        Err(e) => e,
    }
}

/// The error is at `line` and its message has `has`.
fn check(e: &Error, line: u64, has: &str) {
    assert_eq!(e.file, Path::new("leagues/open.yaml"), "{e}");
    assert_eq!(e.line, line, "{e}");
    assert!(e.message.contains(has), "{e}");
}

#[test]
fn good_nested_input_reads() {
    let l: League = from_str("leagues/open.yaml", GOOD).unwrap();
    let event = |id: &str, laps, prize| Event { id: id.into(), laps, prize };
    let want = League {
        name: "Open".into(),
        level: Level::Open,
        open: true,
        events: vec![event("010", 3, Some(5000)), event("sunday-cup", 2, None)],
    };
    assert_eq!(l, want);
}

#[test]
fn error_displays_file_line_column_message() {
    let e = bad::<League>(&GOOD.replace("laps: 2", "laps: two"));
    assert_eq!((e.line, e.column), (10, 11));
    assert_eq!(e.to_string(), format!("leagues/open.yaml:10:11: {}", e.message));
}

#[test]
fn unknown_field_is_an_error() {
    check(&bad::<League>(&GOOD.replace("    laps: 2", "    lap: 2")), 10, "unknown field `lap`");
}

#[test]
fn duplicate_key_is_an_error() {
    check(&bad::<League>(&GOOD.replace("level: open\n", "level: open\nlevel: amateur\n")), 4, "duplicate");
}

#[test]
fn wrong_type_is_an_error() {
    check(&bad::<League>(&GOOD.replace("laps: 3", "laps: 300")), 7, "u8");
    check(&bad::<League>(&GOOD.replace("open: true", "open: [true]")), 4, "");
}

#[test]
fn missing_field_is_an_error() {
    check(&bad::<League>(&GOOD.replace("    laps: 2\n", "")), 9, "missing field `laps`");
}

#[test]
fn bad_enum_value_is_an_error() {
    check(&bad::<League>(&GOOD.replace("level: open", "level: pro")), 3, "unknown variant `pro`");
}

#[test]
fn anchors_aliases_and_merge_keys_are_errors() {
    let alias = "name: Open\nlevel: open\nopen: true\nevents:\n  - &cup {id: a, laps: 1}\n  - *cup\n";
    check(&bad::<League>(alias), 5, "anchors and aliases");
    check(&bad::<League>("name: &n Open\n"), 1, "anchors and aliases");
    check(&bad::<Text>("# c\ntext: *x\n"), 2, "unknown");
    check(&bad::<Typed>("note: a\n<<: {count: 1}\n"), 2, "merge key");
}

#[test]
fn tab_indent_is_an_error() {
    let e = bad::<League>(&GOOD.replace("  - id: sunday-cup", "\t- id: sunday-cup"));
    check(&e, 9, "a tab in the indentation");
    assert_eq!(e.column, 1);
    check(&bad::<League>(&GOOD.replace("    laps: 2", "  \t  laps: 2")), 10, "a tab");
    check(&bad::<Text>("text: |\n  a\n  \tb\n"), 3, "a tab");
    let t: Text = from_str("t.yaml", "text: \"a\tb\" # \t\n").unwrap();
    assert_eq!(t.text, "a\tb");
}

#[test]
fn guessed_scalars_stay_text() {
    for s in ["no", "yes", "on", "off", "010", "1e3", ".inf", "Yes", "NO", "0x10", "1.0", "true"] {
        let t: Text = from_str("t.yaml", &format!("text: {s}\n")).unwrap();
        assert_eq!(t.text, s);
        let quoted: Text = from_str("t.yaml", &format!("text: \"{s}\"\n")).unwrap();
        assert_eq!(quoted.text, s);
    }
}

#[test]
fn null_is_not_text() {
    for s in ["~", "null", ""] {
        let e = bad::<Text>(&format!("# a comment\ntext: {s}\n"));
        check(&e, 2, "quote it");
    }
    let t: Text = from_str("t.yaml", "text: '~'\n").unwrap();
    assert_eq!(t.text, "~");
    let t: Typed = from_str("t.yaml", "note: ~\n").unwrap();
    assert_eq!(t.note, None);
}

#[test]
fn other_types_take_their_own_spellings_only() {
    let t: Typed = from_str("t.yaml", "flag: false\ncount: 10\nratio: 1e3\n").unwrap();
    assert_eq!((t.flag, t.count, t.ratio), (Some(false), Some(10), Some(1000.0)));
    check(&bad::<Typed>("count: 1\nflag: yes\n"), 2, "boolean");
    check(&bad::<Typed>("count: 1\nflag: 'true'\n"), 2, "boolean");
    check(&bad::<Typed>("count: 010\n"), 1, "u32");
    check(&bad::<Typed>("count: 1e3\n"), 1, "u32");
    check(&bad::<Typed>("note: a\nratio: .inf\n"), 2, "finite");
    check(&bad::<Typed>("ratio: .nan\n"), 1, "finite");
    check(&bad::<Typed>("count: 1\nnote: !mine a\n"), 2, "tag");
}

#[test]
fn one_document_per_file() {
    check(&bad::<Text>("text: a\n---\ntext: b\n"), 3, "multiple");
    check(&bad::<League>(""), 1, "");
    check(&bad::<League>("# only a comment\n"), 2, "end of file");
}

#[test]
fn read_names_the_file() {
    let d = std::env::temp_dir().join(format!("assets-yaml-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("open.yaml");
    std::fs::write(&f, "text: a\ntext: b\n").unwrap();
    let e = read::<Text>(&f).unwrap_err();
    assert_eq!((e.file.as_path(), e.line), (f.as_path(), 2));
    std::fs::write(&f, "text: on\n").unwrap();
    assert_eq!(read::<Text>(&f).unwrap().text, "on");
    let missing = d.join("none.yaml");
    let e = read::<Text>(&missing).unwrap_err();
    assert_eq!(e.line, 0);
    assert!(e.to_string().starts_with(&format!("{}: ", missing.display())), "{e}");
    std::fs::remove_dir_all(&d).unwrap();
}
