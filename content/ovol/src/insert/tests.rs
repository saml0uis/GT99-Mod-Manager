use super::*;
use crate::models::records::insert::Fact;

fn record() -> Insert {
    let fact = |id: &str, set: Set, line: u32| Fact { id: id.into(), set, line };
    Insert {
        file: "assets/insert/gt4.yaml".into(),
        facts: vec![
            fact("gt4-org-0002", Set::Maker("nissan".into()), 3),
            fact("gt4-mazd0014", Set::DataFrom("gt4-mazd0059".into()), 4),
            fact("gt4-rov10001", Set::Note(NOT_IN_GAME.into()), 5),
            fact("gt4-oval", Set::Layout(CourseLayout::PointToPoint), 6),
        ],
        spellings: Vec::new(),
    }
}

#[test]
fn a_record_gives_its_entries_and_marks() {
    let i = Inserts::of_record(&record());
    assert_eq!(i.entries.len(), 4);
    let e = Entry { line: 3, id: "gt4-org-0002".into(), field: Field::Maker, value: "nissan".into() };
    assert_eq!(i.entries[0], e);
    assert_eq!(i.get("gt4-mazd0014", Field::DataFrom).map(|e| e.value.as_str()), Some("gt4-mazd0059"));
    assert_eq!(i.get("gt4-oval", Field::Layout).map(|e| e.value.as_str()), Some("point-to-point"));
    let applied: Vec<&Entry> = i.of("gt4-mazd0014").collect();
    let step = i.step(&applied).expect("a step");
    assert_eq!(step.tool.name, TOOL);
    let want = [("data_from", "gt4-mazd0059"), ("insert", "assets/insert/gt4.yaml:4")];
    assert_eq!(step.settings, want.map(|(k, v)| (k.to_string(), v.to_string())));
    assert!(i.step(&[]).is_none());
    let o = Origin { made_by: vec![step], ..Origin::default() };
    assert_eq!(inserted(&o, Field::DataFrom), vec!["gt4-mazd0059"]);
    assert!(inserted(&o, Field::Note).is_empty());
    let e = i.only(&[Field::Maker]).expect_err("other fields");
    assert!(e.0.contains("assets/insert/gt4.yaml:4: data_from is not a field of this file"), "{}", e.0);
}

#[test]
fn entries_of_unknown_items_are_left_out() {
    let all = Inserts::of_record(&record());
    let mut i = all.clone();
    assert!(i.keep_known(|_| true).is_empty() && i == all);
    let gone = i.keep_known(|id| id != "gt4-mazd0059");
    assert_eq!(gone, ["assets/insert/gt4.yaml:4: not used: no item gt4-mazd0059 on this disc"]);
    assert_eq!(i.entries.len(), 3);
}

#[test]
fn the_editions_and_the_title_codes() {
    let car = Fact { id: "gt2-aaaan~x".into(), set: Set::Maker("newone".into()), line: 2 };
    let maker = |id: &str, gt1: Option<&str>, gt2: Option<u8>, gt4: Option<u8>| Maker {
        id: id.into(),
        names: vec![("en-US".into(), id.into())],
        kind: crate::models::records::meta::MakerKind::Maker,
        parent: None,
        country: None,
        gt1: gt1.map(str::to_string),
        gt2,
        gt3: None,
        gt4,
    };
    let d = Decided {
        makers: Makers { makers: vec![maker("nissan", Some("n"), Some(24), Some(43))] },
        titles: vec![("gt4".into(), record())],
        editions: Insert { file: "assets/insert/editions.yaml".into(), facts: vec![car], spellings: Vec::new() },
        editions_makers: Makers { makers: vec![maker("newone", None, None, None)] },
        ..Decided::default()
    };
    let e = d.editions();
    assert_eq!((e.maker_of("gt2-aaaan~x"), e.maker_of("gt2-aaaan"), e.makers.len()), (Some("newone"), None, 1));
    assert!(e.step("gt2-aaaan~x").is_some() && e.step("gt2-ccccn~x").is_none());
    let codes = (d.gt1_maker("n"), d.gt2_maker(24), d.gt4_maker(43), d.gt4_maker(1));
    assert_eq!(codes, (Some("nissan"), Some("nissan"), Some("nissan"), None));
    assert!(d.inserts("gt4").is_ok() && d.inserts("gt3").is_err());
}
