use super::*;
use crate::format::codec::{decode_blocks, encode_blocks};
use crate::models::records::event::{EventKind, Rewards};
use crate::models::records::value::Value;

fn plan() -> EventPlan {
    let param = |name: &str, value: Value| Param { name: name.into(), value };
    EventPlan {
        event: Event {
            id: "gtl-event-open-a".into(),
            names: vec![("en-US".into(), "A Cup".into())],
            kind: EventKind::Race,
            group: Some("Cups".into()),
            order: 3,
            races: Vec::new(),
            license: None,
            requires: Vec::new(),
            rules: vec![param("power_max", Value::Int(150))],
            rewards: Rewards { credits_by_place: vec![10, 5], bonus: Some(50), ..Rewards::default() },
            params: vec![param(LEVEL, Value::Text("b".into())), param(APART, Value::Int(1))],
            rows: Vec::new(),
        },
        league: "open".into(),
        format: Format::Series,
        rounds: vec![Round {
            laps: 2,
            minutes: None,
            courses: vec![
                RoundCourse { id: "gt4-a".into(), laps: None },
                RoundCourse { id: "gt2-a".into(), laps: Some(7) },
            ],
        }],
        grid: 6,
        prizes: vec!["gt4-x".into(), "gt2-x".into()],
        prize_when: Some("series_win".into()),
        needs: vec![Need::Prize, Need::Wet],
        rivals_not: Some(RivalsNot { tag: "rally".into(), courses: vec!["gt3-t".into()] }),
        stock: vec![param("year_max", Value::Int(1979))],
        complete: Complete::AnyWon,
        series: SeriesRules { same_car: true, tuning_between: false, leave: Leave::Forfeit },
    }
}

#[test]
fn the_records_read_back_as_written() {
    let league = League {
        id: "open".into(),
        name: "Open League".into(),
        physics: "classic".into(),
        pages: vec![LeaguePage { name: "Cups".into(), events: vec!["gtl-event-open-a".into()] }],
        licenses: vec!["none".into(), "b".into()],
        events: vec![Placed { pattern: "gt3-event-d*-0002".into(), reason: "the second race".into() }],
        kinds: vec!["endurance".into()],
    };
    let words = EventWords {
        course_groups: vec![CourseGroup { name: "wet".into(), courses: vec!["gt3-route5".into()] }],
        car_tags: vec![
            TagWords { tags: vec!["kcar".into()], words: "K cars".into() },
            TagWords { tags: vec!["groupc".into(), "lmp".into()], words: "Group C cars or prototypes".into() },
        ],
    };
    let p = Program { leagues: vec![league], words, plans: vec![plan()] };
    let b = encode_blocks(&p).unwrap();
    assert_eq!(decode_blocks::<Program>(&b, "program").unwrap(), p);
    assert_eq!(p.words.courses("wet"), ["gt3-route5"]);
    assert!(p.words.courses("snow").is_empty());
    assert_eq!(p.words.tag_words(&["kcar"]), Some("K cars"));
    assert_eq!(p.words.tag_words(&["groupc", "lmp"]), Some("Group C cars or prototypes"));
    assert_eq!(p.words.tag_words(&["lmp"]), None);
    assert_eq!(league_id("open"), "gtl-league-open");
}
