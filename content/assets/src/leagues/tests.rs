use ovol::models::records::event::{EventKind, Param};
use ovol::models::records::league::{
    APART, Complete, EventPlan, Format, LEVEL, Leave, Need, PACE, PART_TIER, RivalsNot, RoundCourse, SeriesRules,
};
use ovol::models::records::value::Value;

use super::layout::numbered;
use super::plan::{param, texts};
use super::*;

const GROUPS_TEXT: &str = "version: 1\ngroups:\n  snow: [gt4-icerace]\n  wet: [gt3-route5]\n";
const TAGS_TEXT: &str = "version: 1\ntags:\n  - { tags: [kcar], words: \"K cars\" }\n  \
    - { tags: [kcar, old], words: \"old K cars\" }\n";
const LEAGUE: &str = "version: 1\nid: open\nname: \"Open League\"\nphysics: classic\n";
const DISCS: &str = "version: 1\nlicenses: [none, b]\nevents:\n  - id: \"gt3-event-d*-0001\"\n    \
    reason: \"the set's first race\"\nkinds: [endurance]\n";
const CUPS: &str = "version: 1\nname: \"Cups\"\n";
const LONG: &str = "version: 1\nname: \"Long\"\n";
const HEAD: &str = "version: 1\nid: gtl-event-a\nname: \"A Cup\"\n";
const RACE: &str = "races:\n  - laps: 2\n    courses: [gt4-a, gt2-a]\n    stand_in_laps: { gt2-a: 5 }\npays: [10, 5]\n";
/// The event `a`'s file, as the errors name it.
const A: &str = "assets/leagues/open/pages/01-cups/02-a.yaml";

fn file(path: &str, text: &str) -> File {
    File { path: path.into(), text: text.into() }
}

/// The folder with the Open League: the page Cups with the event `b` and then the event `a` (its text is `a`),
/// and the page Long with none.
fn open(a: &str) -> Vec<File> {
    let b = HEAD.replace("gtl-event-a", "gtl-event-b").replace("A Cup", "B Cup") + RACE;
    vec![
        file(GROUPS_FILE, GROUPS_TEXT),
        file(TAGS_FILE, TAGS_TEXT),
        file("README.md", ""),
        file("open/league.yaml", LEAGUE),
        file("open/discs.yaml", DISCS),
        file("open/pages/01-cups/page.yaml", CUPS),
        file("open/pages/01-cups/01-b.yaml", &b),
        file("open/pages/01-cups/02-a.yaml", a),
        file("open/pages/02-long/page.yaml", LONG),
    ]
}

/// `files` with the file at `path` put in or changed to `text`.
fn put(mut files: Vec<File>, path: &str, text: &str) -> Vec<File> {
    files.retain(|f| f.path != path);
    files.push(file(path, text));
    files
}

/// The folder of [`open`] with `more` after the event `a`'s head, before its one race.
fn with(more: &str) -> Result<Program, String> {
    from_files(&open(&format!("{HEAD}{more}{RACE}")))
}

fn a(p: &Program) -> &EventPlan {
    p.plans.iter().find(|x| x.event.id == "gtl-event-a").unwrap()
}

#[test]
fn a_league_and_its_events_read() {
    let p = with("").unwrap();
    let l = &p.leagues[0];
    assert_eq!((l.id.as_str(), l.name.as_str(), l.physics.as_str()), ("open", "Open League", "classic"));
    let cups = LeaguePage { name: "Cups".into(), events: vec!["gtl-event-b".into(), "gtl-event-a".into()] };
    assert_eq!((&l.pages[0], l.pages[1].events.len()), (&cups, 0));
    assert_eq!((l.licenses.join(" "), l.kinds.join(" ")), ("none b".to_string(), "endurance".to_string()));
    assert_eq!(l.events[0].pattern, "gt3-event-d*-0001");
    assert_eq!(p.words.courses("wet"), ["gt3-route5".to_string()]);
    assert_eq!(p.words.tag_words(&["kcar", "old"]), Some("old K cars"));
    // in the order of the page, counted from 0
    let order: Vec<(&str, u32)> = p.plans.iter().map(|x| (x.event.id.as_str(), x.event.order)).collect();
    assert_eq!(order, [("gtl-event-b", 0), ("gtl-event-a", 1)]);
    // what is left out
    let e = a(&p);
    assert_eq!((e.format, e.grid, e.complete, e.series), (Format::Single, 6, Complete::AllWon, SeriesRules::default()));
    assert_eq!((e.event.kind.clone(), e.event.group.as_deref()), (EventKind::Race, Some("Cups")));
    assert!(e.event.rules.is_empty() && e.stock.is_empty() && e.prizes.is_empty() && e.needs.is_empty());
    assert_eq!(e.event.params, [param(APART, Value::Int(1))]);
    assert_eq!(e.rounds[0].courses[1], RoundCourse { id: "gt2-a".into(), laps: Some(5) });
    assert_eq!((e.rounds[0].laps, e.rounds[0].courses[0].laps), (2, None));
    assert_eq!(e.event.rewards.credits_by_place, [10, 5]);
}

#[test]
fn every_field_of_an_event() {
    let more = "format: series\nentry:\n  year: { min: 1990 }\n  power_hp: { min: 100, max: 150 }\n  \
        torque_nm: { max: 200 }\n  weight_kg: { min: 800, max: 1200 }\n  hp_per_tonne: { max: 180 }\n  \
        displacement_cc: { min: 600, max: 2000 }\n  length_mm: { max: 4000 }\n  drivetrain: FF\n  aspiration: na\n  \
        car_kind: road\n  countries: [JP, GB]\n  makers: [honda]\n  tags: [kcar]\n  not_tags: [race_car]\n  \
        cars: [gt2-h2cnr]\n  tires: dirt\n  tires_max: sports\n  tuning: normal\n  \
        parts: { turbo: none, muffler: 2, brakes: any }\nstock:\n  power_hp: { max: 120 }\n\
        opponents:\n  level: a\n  pace_s: [100, 110.5]\n  grid: 4\n  apart: false\npart_tier: 2\n\
        title_bonus: 500\nprize:\n  cars: [gt4-x, gt2-x]\n  when: win\nneeds: [prize, wet]\n\
        rivals_not:\n  tag: rally\n  courses: [gt4-b]\npoints: [9, 6, 4]\n\
        series:\n  same_car: false\n  tuning_between: false\n  leave: forfeit\n";
    let two = "races:\n  - laps: 2\n    courses: [gt4-a]\n  - laps: 3\n    courses: [gt4-b]\npays: [10]\n";
    let text = format!("{HEAD}{more}{two}");
    let p = from_files(&open(&text)).unwrap();
    let e = a(&p);
    let int = |name: &str| career_int(&e.event.rules, name);
    // the rules in the order the file writes them, as the entry check names them
    let names: Vec<&str> = e.event.rules.iter().map(|r| r.name.as_str()).collect();
    let want = [
        "year_min", "power_min", "power_max", "torque_max_nm", "weight_min_kg", "weight_max_kg", "hp_per_tonne_max",
        "displacement_min_cc", "displacement_max_cc", "length_max_mm", "drivetrain", "aspiration", "car_kind",
        "countries", "makers", "tags", "not_tags", "cars", "tires", "tires_max", "tuning", "parts",
    ];
    assert_eq!(names, want);
    assert_eq!((int("year_min"), int("power_max"), int("length_max_mm")), (Some(1990), Some(150), Some(4000)));
    // (a kind with `any` has no limit)
    let parts = e.event.rules.iter().find(|r| r.name == "parts").unwrap();
    assert_eq!(parts.value, texts(&["turbo=0".into(), "muffler=2".into()]));
    assert_eq!(e.stock, [param("power_max", Value::Int(120))]);
    let params: Vec<(&str, &Value)> = e.event.params.iter().map(|x| (x.name.as_str(), &x.value)).collect();
    let want = [
        (PART_TIER, Value::Int(2)),
        (LEVEL, Value::Text("a".into())),
        (PACE[0], Value::Int(100_000)),
        (PACE[1], Value::Int(110_500)),
    ];
    assert_eq!(params, want.iter().map(|x| (x.0, &x.1)).collect::<Vec<_>>());
    assert_eq!((e.format, e.grid, e.rounds.len()), (Format::Series, 4, 2));
    assert_eq!((e.event.rewards.bonus, e.event.rewards.points_by_place.clone()), (Some(500), vec![9, 6, 4]));
    assert_eq!((e.prizes.len(), e.prize_when.as_deref()), (2, Some("win")));
    assert_eq!(e.needs, [Need::Prize, Need::Wet]);
    assert_eq!(e.rivals_not, Some(RivalsNot { tag: "rally".into(), courses: vec!["gt4-b".into()] }));
    assert_eq!(e.series, SeriesRules { same_car: false, tuning_between: false, leave: Leave::Forfeit });
    // an endurance event by the clock; single races with their own end
    let long = with("format: endurance\n").unwrap();
    assert_eq!((a(&long).format, a(&long).event.kind.clone()), (Format::Endurance, EventKind::Endurance));
    let clock = RACE.replace("laps: 2", "minutes: 90").replace("    stand_in_laps: { gt2-a: 5 }\n", "");
    let text = format!("{HEAD}format: endurance\n{clock}");
    let p = from_files(&open(&text)).unwrap();
    assert_eq!((a(&p).rounds[0].minutes, a(&p).rounds[0].laps), (Some(90), 0));
    assert_eq!(a(&with("complete: any_won\n").unwrap()).complete, Complete::AnyWon);
}

fn career_int(rules: &[Param], name: &str) -> Option<i64> {
    rules.iter().find(|r| r.name == name).and_then(|r| match r.value {
        Value::Int(n) => Some(n),
        _ => None,
    })
}

/// Each error names its file and line, and says which field is wrong.
#[test]
fn a_wrong_event_is_an_error_with_its_line() {
    let file = A;
    let mut wrong = Vec::new();
    for (more, line, why) in [
        ("color: red\n", 4, "color"),
        ("format: cup\n", 4, "cup"),
        ("format: series\n", 6, "a series has two races or more"),
        ("entry:\n  power_hp: { min: 200, max: 100 }\n", 5, "power_hp: min 200 is above max 100"),
        ("entry:\n  power_hp: {}\n", 5, "neither min nor max"),
        ("entry:\n  power_kw: { max: 100 }\n", 5, "power_kw"),
        ("entry:\n  drivetrain: AWD\n", 5, "drivetrain `AWD`: not one of FF, FR, MR, RR, 4WD"),
        ("entry:\n  tags: [roadster]\n", 5, "tags `roadster`: not a tag with words in car-tags.yaml"),
        ("entry:\n  countries: [Japan]\n", 5, "countries `Japan`"),
        ("entry:\n  cars: [h2cnr]\n", 5, "cars `h2cnr`: not a car's content ID"),
        ("entry:\n  parts:\n    nitrous: none\n", 6, "parts `nitrous`: not a part kind"),
        ("entry:\n  parts:\n    turbo: 0\n", 6, "highest stage"),
        ("entry:\n  tuning: wild\n", 5, "tuning `wild`"),
        ("stock:\n  tuning: none\n", 5, "stock tuning: the car as bought has no parts"),
        ("stock: {}\n", 4, "stock: empty"),
        ("opponents:\n  level: z\n", 5, "level `z`"),
        ("opponents:\n  pace_s: [110, 100]\n", 5, "the fastest lap first"),
        ("opponents:\n  grid: 7\n", 5, "grid 7: 2 to 6"),
        ("title_bonus: 5\n", 4, "only a series has a title"),
        ("points: [3, 2]\n", 4, "only a series has points"),
        ("series:\n  leave: forfeit\n", 5, "series: only for format series"),
        ("format: endurance\ncomplete: all_won\n", 5, "complete: only for format single"),
        ("prize:\n  cars: [gt4-x]\n  when: series_win\n", 6, "the event is no series"),
        ("needs: [prize]\n", 4, "the event has no prize cars"),
        ("rivals_not:\n  tag: Rally\n  courses: [gt4-b]\n", 5, "rivals_not tag `Rally`"),
    ] {
        let e = with(more).err().unwrap_or_default();
        if !(e.starts_with(&format!("{file}:{line}:")) && e.contains(why)) {
            wrong.push(format!("{more:?}: {e}"));
        }
    }
    for (from, to, line, why) in [
        ("version: 1\nid: gtl-event-a", "version: 2\nid: gtl-event-a", 1, "this build reads version 1"),
        ("id: gtl-event-a", "id: event-a", 2, "not gtl-event-<name>"),
        ("id: gtl-event-a", "id: gtl-event-c", 2, "the file is named a after its number"),
        ("name: \"A Cup\"", "name: \" A Cup\"", 3, "name: empty, or with spaces around it"),
        ("name: \"A Cup\"\n", "name: \"A Cup\"\nleague: open\n", 4, "league"),
        ("name: \"A Cup\"\n", "name: \"A Cup\"\npage: \"Cups\"\n", 4, "page"),
        ("laps: 2", "laps: 256", 5, "laps 256: 1 to 255"),
        ("laps: 2", "minutes: 60", 5, "only an endurance event"),
        ("laps: 2\n    ", "", 5, "laps or minutes"),
        ("[gt4-a, gt2-a]", "[gt4-a, gt4-a]", 6, "course gt4-a twice"),
        ("[gt4-a, gt2-a]", "[gt4-a, laguna]", 6, "course `laguna`"),
        ("{ gt2-a: 5 }", "{ gt2-b: 5 }", 7, "stand_in_laps gt2-b: not one of the race's courses"),
        ("pays: [10, 5]", "pays: []", 8, "pays"),
        ("pays: [10, 5]\n", "", 1, "missing field `pays`"),
    ] {
        let text = format!("{HEAD}{RACE}").replace(from, to);
        assert_ne!(text, format!("{HEAD}{RACE}"), "{from}");
        let e = from_files(&open(&text)).err().unwrap_or_default();
        if !(e.starts_with(&format!("{file}:{line}:")) && e.contains(why)) {
            wrong.push(format!("{to:?}: {e}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_wrong_league_is_an_error_with_its_line() {
    let event = format!("{HEAD}{RACE}");
    let mut wrong = Vec::new();
    for (path, from, to, line, why) in [
        ("open/league.yaml", "id: open", "id: beginner", 2, "the game has pages for"),
        ("open/league.yaml", "id: open", "id: master", 2, "the folder is named open"),
        ("open/league.yaml", "physics: classic", "physics: arcade", 4, "physics `arcade`"),
        ("open/league.yaml", "physics: classic\n", "physics: classic\npages: []\n", 5, "pages"),
        ("open/league.yaml", "version: 1", "version: 3", 1, "this build reads version 1"),
        ("open/discs.yaml", "[none, b]", "[none, c]", 2, "license `c`"),
        ("open/discs.yaml", "kinds: [endurance]", "kinds: [rally]", 6, "kind `rally`"),
        ("open/discs.yaml", "gt3-event-d*-0001", "gt3-event-*-*", 4, "at most one `*`"),
        ("open/discs.yaml", "reason: \"the set's first race\"", "reason: \"\"", 5, "say why"),
        ("open/discs.yaml", "version: 1\n", "", 1, "missing field `version`"),
        ("open/pages/02-long/page.yaml", "name: \"Long\"", "name: \"Cups\"", 2, "page Cups twice"),
        ("open/pages/02-long/page.yaml", "name: \"Long\"", "name: \"Long \"", 2, "page name: empty, or with spaces"),
        ("open/pages/02-long/page.yaml", "name: \"Long\"\n", "name: \"Long\"\nevents: []\n", 3, "events"),
        ("open/pages/02-long/page.yaml", "name: \"Long\"\n", "name: \"Long\"\nvalues: [1]\n", 3, "a map of event"),
        (GROUPS_FILE, "wet:", "night:", 4, "group `night`"),
        (TAGS_FILE, "[kcar, old]", "[kcar]", 4, "kcar twice"),
    ] {
        let files = open(&event);
        let text = files.iter().find(|f| f.path == path).unwrap().text.replace(from, to);
        let e = from_files(&put(files, path, &text)).err().unwrap_or_default();
        if !(e.starts_with(&format!("assets/leagues/{path}:{line}:")) && e.contains(why)) {
            wrong.push(format!("{to:?}: {e}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // a license level in two leagues
    let files = put(open(&event), "master/league.yaml", &LEAGUE.replace("id: open", "id: master"));
    let e = from_files(&put(files, "master/discs.yaml", "version: 1\nlicenses: [s, none]\n")).unwrap_err();
    assert_eq!(e, "assets/leagues/master/discs.yaml:2:15: license none is in league open already");
    // an ID in two files
    let e = from_files(&put(open(&event), "open/pages/02-long/01-a.yaml", &event)).unwrap_err();
    assert_eq!(e, format!("assets/leagues/open/pages/02-long/01-a.yaml:2:5: id gtl-event-a: {A} has this ID already"));
    // a league needs no pages, no values and no disc events
    let alone = [file(GROUPS_FILE, GROUPS_TEXT), file(TAGS_FILE, TAGS_TEXT), file("open/league.yaml", LEAGUE)];
    let p = from_files(&alone).unwrap();
    assert!(p.leagues[0].pages.is_empty() && p.leagues[0].licenses.is_empty() && p.plans.is_empty());
}

/// The order is the numbers', league by league in the order of the ladder; a number is no part of a name.
#[test]
fn the_numbers_give_the_order() {
    let event = |id: &str| format!("{HEAD}{RACE}").replace("gtl-event-a", &format!("gtl-event-{id}"));
    let mut files = vec![
        file(GROUPS_FILE, GROUPS_TEXT),
        file(TAGS_FILE, TAGS_TEXT),
        file("open/league.yaml", LEAGUE),
        file("master/league.yaml", &LEAGUE.replace("id: open", "id: master")),
        file("master/pages/01-cups/page.yaml", CUPS),
        file("master/pages/01-cups/01-m.yaml", &event("m")),
        file("open/pages/20-cups/page.yaml", CUPS),
        file("open/pages/20-cups/02-a.yaml", &event("a")),
        file("open/pages/20-cups/10-b.yaml", &event("b")),
        file("open/pages/20-cups/01-z.yaml", &event("z")),
        file("open/pages/03-long/page.yaml", LONG),
        file("open/pages/03-long/99-c.yaml", &event("c")),
    ];
    let p = from_files(&files).unwrap();
    let ids: Vec<&str> = p.plans.iter().map(|x| &x.event.id[EVENT_PREFIX.len()..]).collect();
    assert_eq!(ids, ["c", "z", "a", "b", "m"]);
    assert!(p.plans.iter().enumerate().all(|(n, x)| x.event.order == n as u32));
    let pages: Vec<(&str, String)> = p.leagues[0].pages.iter().map(|x| (x.name.as_str(), x.events.join(" "))).collect();
    let want = [("Long", "gtl-event-c".to_string()), ("Cups", "gtl-event-z gtl-event-a gtl-event-b".to_string())];
    assert_eq!(pages, want);
    let groups: Vec<Option<&str>> = p.plans.iter().map(|x| x.event.group.as_deref()).collect();
    assert_eq!(groups, [Some("Long"), Some("Cups"), Some("Cups"), Some("Cups"), Some("Cups")]);
    assert_eq!((p.plans[0].league.as_str(), p.plans[4].league.as_str()), ("open", "master"));

    assert_eq!((numbered("01-cups"), numbered("10-a-b")), (Some(("01", "cups")), Some(("10", "a-b"))));
    for name in ["cups", "1-cups", "001-cups", "01cups", "01-", "01-Cups", "ab-cups", "01_cups"] {
        assert_eq!(numbered(name), None, "{name}");
    }
    let mut fails = |path: &str, text: &str, at: &str, why: &str| {
        files.push(file(path, text));
        let e = from_files(&files).unwrap_err();
        assert!(e.starts_with(&format!("assets/leagues/{at}: ")) && e.contains(why), "{path}: {e}");
        files.pop();
    };
    // no number; a number twice
    fails("open/pages/03-long/d.yaml", &event("d"), "open/pages/03-long/d.yaml", "`d.yaml` has no number");
    fails("open/pages/sprints/page.yaml", CUPS, "open/pages/sprints/page.yaml", "`sprints` has no number");
    let twice = "the number 02 is 02-a.yaml's too";
    fails("open/pages/20-cups/02-d.yaml", &event("d"), "open/pages/20-cups/02-d.yaml", twice);
    fails("open/pages/03-sprints/page.yaml", CUPS, "open/pages/03-sprints", "the number 03 is 03-long's too");
    // files the layout does not have
    fails("open.yaml", LEAGUE, "open.yaml", "not a file the build knows");
    fails("beginner/league.yaml", LEAGUE, "beginner/league.yaml", "open, amateur, professional, master, endurance");
    fails("open/events.yaml", "", "open/events.yaml", "league.yaml, values.yaml, discs.yaml and pages/");
    fails("open/pages/page.yaml", CUPS, "open/pages/page.yaml", "a folder a page");
    fails("open/pages/03-long/notes.txt", "", "open/pages/03-long/notes.txt", "NN-<event>.yaml");
    fails("open/pages/03-long/more/01-d.yaml", &event("d"), "open/pages/03-long/more/01-d.yaml", "not a file");
    // files it must have
    fails("open/pages/04-more/01-d.yaml", &event("d"), "open/pages/04-more/page.yaml", "missing");
    fails("amateur/values.yaml", "version: 1\n", "amateur/league.yaml", "missing");
    let e = from_files(&files[1..]).unwrap_err();
    assert_eq!(e, "assets/leagues/course-groups.yaml: missing");
}

/// An event takes its league's values, then its page's, then its own file.
#[test]
fn an_event_takes_the_values_under_it() {
    let values = "version: 1\nformat: series\nentry:\n  car_kind: road\n  power_hp: { max: 150 }\n\
        opponents:\n  level: b\n  grid: 4\npart_tier: 1\npays: [30, 20, 10]\n";
    let page = "version: 1\nname: \"Cups\"\nvalues:\n  entry:\n    tires: dirt\n  opponents:\n    level: a\n  \
        title_bonus: 500\n";
    let two = "races:\n  - laps: 2\n    courses: [gt4-a]\n  - laps: 3\n    courses: [gt4-b]\n";
    let layered = |event: &str| {
        let files = put(open(&format!("{HEAD}{event}{two}")), "open/values.yaml", values);
        let files = put(files, "open/pages/01-cups/page.yaml", page);
        let b = HEAD.replace("gtl-event-a", "gtl-event-b") + two;
        from_files(&put(files, "open/pages/01-cups/01-b.yaml", &b))
    };
    // an event with nothing of its own
    let p = layered("").unwrap();
    let e = a(&p);
    let names = |e: &EventPlan| e.event.rules.iter().map(|r| r.name.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!(names(e), "car_kind power_max tires");
    assert_eq!((e.format, e.grid, e.event.rewards.bonus), (Format::Series, 4, Some(500)));
    assert_eq!(e.event.rewards.credits_by_place, [30, 20, 10]);
    let params: Vec<(&str, &Value)> = e.event.params.iter().map(|x| (x.name.as_str(), &x.value)).collect();
    let (tier, level, apart) = (Value::Int(1), Value::Text("a".into()), Value::Int(1));
    assert_eq!(params, [(PART_TIER, &tier), (LEVEL, &level), (APART, &apart)]);
    // its own values: a map merges, a list replaces, `~` drops; a rule keeps the place of its first layer
    let own = "entry:\n  tags: [kcar]\n  power_hp: { min: 100 }\n  tires: ~\nopponents:\n  grid: 2\n\
        pays: [9]\ntitle_bonus: ~\n";
    let p = layered(own).unwrap();
    let e = a(&p);
    assert_eq!(names(e), "car_kind power_min power_max tags");
    assert_eq!((e.grid, e.event.rewards.bonus, e.event.rewards.credits_by_place.clone()), (2, None, vec![9]));
    assert_eq!(career_int(&e.event.rules, "power_max"), Some(150));
    // the other event of the page is as before
    let b = p.plans.iter().find(|x| x.event.id == "gtl-event-b").unwrap();
    assert_eq!((names(b), b.grid), ("car_kind power_max tires".to_string(), 4));
    // a page without values, a league without: the same as the event's own file
    let alone = from_files(&open(&format!("{HEAD}format: series\n{two}pays: [1]\n"))).unwrap();
    assert_eq!((a(&alone).format, a(&alone).grid, a(&alone).event.rules.len()), (Format::Series, 6, 0));

    // an error names the layer's file and line, and the event it was read for
    let read_for = format!("read for {A})");
    let wrong = |path: &str, from: &str, to: &str| {
        let files = put(open(&format!("{HEAD}{two}")), "open/values.yaml", values);
        let mut files = put(files, "open/pages/01-cups/page.yaml", page);
        files.retain(|f| f.path != "open/pages/01-cups/01-b.yaml");
        let text = files.iter().find(|f| f.path == path).unwrap().text.replace(from, to);
        assert!(!to.is_empty() && text.contains(to), "{from}");
        from_files(&put(files, path, &text)).err().unwrap_or_default()
    };
    // (a value that a later layer replaces is not read)
    assert_eq!(wrong("open/values.yaml", "level: b", "level: z"), "");
    let e = wrong("open/values.yaml", "grid: 4", "grid: 9");
    assert!(e.starts_with("assets/leagues/open/values.yaml:8:9: grid 9: 2 to 6 (the league's values, "), "{e}");
    assert!(e.ends_with(&read_for), "{e}");
    let e = wrong("open/values.yaml", "car_kind: road", "car_colour: red");
    assert!(e.starts_with("assets/leagues/open/values.yaml:4:3: ") && e.contains("car_colour"), "{e}");
    assert!(e.ends_with(&read_for), "{e}");
    let e = wrong("open/pages/01-cups/page.yaml", "level: a", "level: z");
    assert!(e.starts_with("assets/leagues/open/pages/01-cups/page.yaml:7:12: level `z`"), "{e}");
    assert!(e.contains("(the page's values, ") && e.ends_with(&read_for), "{e}");
    let e = wrong("open/pages/01-cups/page.yaml", "tires: dirt", "tires: slick");
    assert!(e.starts_with("assets/leagues/open/pages/01-cups/page.yaml:5:12: tires `slick`"), "{e}");
    // the event's own value: no layer is named
    let e = layered("opponents:\n  grid: 9\n").unwrap_err();
    assert!(e.starts_with(&format!("{A}:5:9: grid 9")) && !e.contains("read for"), "{e}");
    // what values cannot give, and a values file's version
    let e = wrong("open/values.yaml", "part_tier: 1", "id: gtl-event-a");
    assert_eq!(e, "assets/leagues/open/values.yaml:9:1: id: each event writes its own");
    let e = wrong("open/pages/01-cups/page.yaml", "title_bonus: 500", "name: \"A Cup\"");
    assert_eq!(e, "assets/leagues/open/pages/01-cups/page.yaml:8:3: name: each event writes its own");
    let e = wrong("open/values.yaml", "version: 1", "version: 2");
    assert_eq!(e, "assets/leagues/open/values.yaml:1:10: version 2: this build reads version 1");
    let e = wrong("open/values.yaml", "version: 1\n", "# no version\n");
    assert_eq!(e, "assets/leagues/open/values.yaml:1:1: missing field `version`");
}

/// The repository's own folder reads, every event on a page of its league.
#[test]
fn the_repository_reads() {
    let p = read(&crate::repository().join(FOLDER)).unwrap();
    let ids: Vec<&str> = p.leagues.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, LEAGUES);
    let listed: Vec<&String> = p.leagues.iter().flat_map(|l| &l.pages).flat_map(|x| &x.events).collect();
    let planned: Vec<&String> = p.plans.iter().map(|x| &x.event.id).collect();
    assert!(!planned.is_empty() && listed == planned);
}
