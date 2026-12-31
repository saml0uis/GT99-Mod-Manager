use super::*;
use crate::io::Ovol;

/// Written twice the same; read back as given; seen by no OVol root; missing, cut or stopped: an error.
#[test]
fn the_games_own_files() {
    let root = std::env::temp_dir().join(format!("ovol2-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pics = [Picture { name: "logo".into(), width: 2, height: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] }];
    let (a, b) = (root.join("a"), root.join("b"));
    let mut decided = Decided {
        titles: TITLES.map(|t| (t.to_string(), Insert { file: format!("{t}.yaml"), ..Insert::default() })).to_vec(),
        ..Decided::default()
    };
    decided.editions.file = "assets/insert/editions.yaml".into();
    let none = Program::default();
    write(&a, "{ \"pages\": [] }\n", &pics, &decided, &none).unwrap();
    write(&b, "{ \"pages\": [] }\n", &pics, &decided, &none).unwrap();
    for f in [FILE, "index.ovi"] {
        assert_eq!(std::fs::read(a.join("game").join(f)).unwrap(), std::fs::read(b.join("game").join(f)).unwrap());
    }
    let g = read(&a.join("game")).unwrap();
    assert_eq!(g.layout, "{ \"pages\": [] }\n");
    assert_eq!(g.art.piece("logo").map(|p| (p.rect.w, p.rect.h)), Some((2, 1)));
    assert_eq!(super::decided(&a.join("game")).unwrap(), decided);
    assert!(Ovol::open(&a).unwrap().volumes.is_empty(), "no title");
    assert!(read(&root.join("none/game")).is_err());
    assert!(super::decided(&root.join("none/game")).is_err());
    assert_eq!(program(&a.join("game")).unwrap(), none);
    assert!(program(&root.join("none/game")).is_err());
    assert!(write(&b, "", &[Picture { rgba: vec![0; 3], ..pics[0].clone() }], &decided, &none).is_err());
    let wrong = Decided { titles: decided.titles[1..].to_vec(), ..decided.clone() };
    assert!(write(&root.join("c"), "", &pics, &wrong, &none).is_err(), "a title's facts missing");
    // the leagues read back in the ladder's order, the plans by their order
    let league = |id: &str| League { id: id.into(), name: id.to_uppercase(), ..League::default() };
    let plan = |id: &str, order: u32| EventPlan {
        event: crate::models::records::event::Event {
            id: format!("{}{id}", league::EVENT_PREFIX),
            names: Vec::new(),
            kind: crate::models::records::event::EventKind::Race,
            group: Some("Cups".into()),
            order,
            races: Vec::new(),
            license: None,
            requires: Vec::new(),
            rules: Vec::new(),
            rewards: Default::default(),
            params: Vec::new(),
            rows: Vec::new(),
        },
        league: "open".into(),
        format: Default::default(),
        rounds: Vec::new(),
        grid: 6,
        prizes: Vec::new(),
        prize_when: None,
        needs: Vec::new(),
        rivals_not: None,
        stock: Vec::new(),
        complete: Default::default(),
        series: Default::default(),
    };
    let mut p = Program {
        leagues: vec![league("master"), league("open")],
        words: EventWords::default(),
        plans: vec![plan("b", 1), plan("a", 0)],
    };
    write(&root.join("d"), "", &pics, &decided, &p).unwrap();
    p.leagues.reverse();
    p.plans.reverse();
    assert_eq!(program(&root.join("d/game")).unwrap(), p);
    p.plans.push(plan("a", 2));
    assert!(write(&root.join("e"), "", &pics, &decided, &p).is_err(), "an event twice");
    // a byte of the picture changed
    let p = b.join("game").join(FILE);
    let mut d = std::fs::read(&p).unwrap();
    let n = d.len();
    d.truncate(n - 1);
    std::fs::write(&p, &d).unwrap();
    assert!(read(&b.join("game")).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
