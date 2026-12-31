use super::*;

fn row(id: &str, game: &str, own: &str, bodies: &[&str]) -> CarCodes {
    CarCodes {
        id: id.into(),
        game: Some(game.into()),
        own: own.into(),
        assigned: Assigned::Import,
        bodies: bodies
            .iter()
            .map(|b| Body {
                own: "zz02r".into(),
                game: (*b).into(),
                record: None,
            })
            .collect(),
    }
}

#[test]
fn checks() {
    let ok = Codes {
        cars: vec![
            row("gt3-a", "z6skn", "zz01n", &[]),
            row("gt4-b", "zcjcr", "zz01r", &["zcjcs"]),
        ],
    };
    assert!(ok.check().is_empty(), "{:?}", ok.check());
    assert_eq!(ok.get("gt4-b").map(|r| r.own.as_str()), Some("zz01r"));
    assert!(ok.get("gt4-c").is_none());
    let twice = Codes {
        cars: vec![
            row("gt3-a", "z6skn", "zz01n", &[]),
            row("gt4-b", "zcjcr", "zz01r", &["z6skn"]),
        ],
    };
    assert_eq!(
        twice.check().len(),
        2,
        "held twice + wrong body stem: {:?}",
        twice.check()
    );
    let unsorted = Codes {
        cars: vec![row("gt4-b", "zcjcr", "zz01r", &[]), row("gt3-a", "z6skn", "zz01n", &[])],
    };
    assert!(!unsorted.check().is_empty());
    assert!(!valid("a0000"), "not after GT2's own");
    assert!(!valid("zZ01n"));
}
