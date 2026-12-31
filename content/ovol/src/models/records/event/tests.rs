use super::*;
use crate::format::codec::{decode_record, encode_record};

fn p(name: &str, value: Value) -> Param {
    Param {
        name: name.into(),
        value,
    }
}

#[test]
fn round_trip() {
    let e = Event {
        id: "gt2-event-0001".into(),
        names: vec![("en-US".into(), "Sunday Cup".into())],
        kind: EventKind::Series,
        group: Some("beginner".into()),
        order: 0,
        races: vec![Race {
            course: Some("gt2-autumn".into()),
            courses: vec![],
            laps: Some(3),
            opponents: vec!["gt2-car-a".into()],
            targets: vec![],
            params: vec![p("start_speed_kmh", Value::Int(0))],
        }],
        license: None,
        requires: vec![],
        rules: vec![
            p("power_max", Value::Int(280)),
            p("drivetrain", Value::Text("FR".into())),
        ],
        rewards: Rewards {
            credits_by_place: vec![50, 30, 20, 10, 5, 2],
            points_by_place: vec![8, 6, 4, 3, 2, 1],
            bonus: Some(100),
            prizes: vec![Prize {
                car: "0x1234".into(),
                condition: "series_win".into(),
                pick: "random_one".into(),
            }],
            ..Default::default()
        },
        params: vec![],
        rows: vec![],
    };
    let b = encode_record(&e).unwrap();
    assert_eq!(decode_record::<Event>(&b, "event").unwrap(), e);
    let l = License {
        id: "gt4-license-b".into(),
        names: vec![],
        level: "B".into(),
        order: 0,
        requires: vec![],
        tests: vec!["gt4-event-l0101".into()],
        rewards: Rewards::default(),
        params: vec![p("held_rule", Value::Text("all_passed".into()))],
        rows: vec![],
    };
    assert_eq!(
        decode_record::<License>(&encode_record(&l).unwrap(), "license").unwrap(),
        l
    );
    let a = Award {
        id: "gt3-award-50".into(),
        names: vec![],
        condition: vec![p("share_pct", Value::Int(50))],
        rewards: Rewards::default(),
        rows: vec![],
    };
    assert_eq!(decode_record::<Award>(&encode_record(&a).unwrap(), "award").unwrap(), a);
    let o = EventKind::Other("yotsuya".into());
    assert_eq!(
        decode_record::<EventKind>(&encode_record(&o).unwrap(), "kind").unwrap(),
        o
    );
}
