use super::*;
use crate::compression::stored;
use crate::io::{InstallIncomplete, Ovol, Volume};
use crate::models::container::header::LEVEL_PLAY;
use crate::models::container::key::Key;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ovol2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn car(id: &str, salt: u8) -> Contents {
    let mut c = Contents::new();
    c.insert(
        Key {
            id: id.into(),
            kind: 2,
            sub: 0,
        },
        stored(&vec![salt; 3 << 20], 1, LEVEL_PLAY).unwrap(),
    );
    c.insert(
        Key {
            id: id.into(),
            kind: 1,
            sub: 0,
        },
        stored(b"stamp", 1, LEVEL_PLAY).unwrap(),
    );
    c
}

#[test]
fn install_read_hot_swap() {
    let root = tmp("install");
    let note = LockNote {
        whole: false,
        ids: vec!["gtl-car-1".into()],
    };
    let i = Installer::begin(&root, VolumeName::Gtl, Writer::Player, &note).unwrap();
    let dir = root.join("gtl");
    assert_eq!(
        lock_note(&dir).unwrap(),
        Some(note.clone()),
        "the game sees what is changing"
    );
    assert!(
        Installer::begin(&root, VolumeName::Gtl, Writer::Install, &note).is_err(),
        "one installer at a time"
    );
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 1)).unwrap();
    assert!(i.put("Cars/x.ovf", &car("gtl-car-2", 1)).is_err(), "paths are checked");
    let idx = i.commit().unwrap();
    assert_eq!((idx.generation(), idx.files()[0].generation), (1, 1));
    assert_eq!(lock_note(&dir).unwrap(), None);
    assert_eq!(index_generation(&dir).unwrap(), 1);

    let v = Volume::open(&dir).unwrap();
    assert!(v.rebuilt.is_none());
    let k = Key {
        id: "gtl-car-1".into(),
        kind: 2,
        sub: 0,
    };
    assert_eq!(v.unpacked(&k).unwrap().unwrap(), vec![1; 3 << 20]);
    assert_eq!(
        v.unpacked_range(&k, (1 << 20) - 2..(1 << 20) + 2).unwrap().unwrap(),
        vec![1; 4]
    );
    v.verify().unwrap();

    // the same bytes again: same file generation, next index generation
    let i = Installer::begin(
        &root,
        VolumeName::Gtl,
        Writer::Install,
        &LockNote {
            whole: true,
            ids: vec![],
        },
    )
    .unwrap();
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 1)).unwrap();
    let idx = i.commit().unwrap();
    assert_eq!((idx.generation(), idx.files()[0].generation), (2, 1));
    // new bytes: next file generation; the old open volume still reads its own file (rename, not overwrite)
    let i = Installer::begin(&root, VolumeName::Gtl, Writer::Install, &LockNote::default()).unwrap();
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 9)).unwrap();
    assert_eq!(i.commit().unwrap().files()[0].generation, 2);
    assert_eq!(index_generation(&dir).unwrap(), 3, "a running game sees the change");
    let v2 = Ovol::open(&root).unwrap();
    assert_eq!(v2.unpacked(&k).unwrap().unwrap()[0], 9);

    assert!(
        Installer::begin(&root, VolumeName::Meta, Writer::Player, &LockNote::default()).is_err(),
        "meta is ours"
    );
    drop(Installer::begin(&root, VolumeName::Meta, Writer::Install, &LockNote::default()).unwrap());
    assert!(
        !root.join("meta").join(LOCK_NAME).exists(),
        "a dropped installer lets go of the lock"
    );
}

#[test]
fn damage_is_an_item_error() {
    let root = tmp("damage");
    let i = Installer::begin(&root, VolumeName::Gt2, Writer::Install, &LockNote::default()).unwrap();
    i.put("cars/gt2-a.ovf", &car("gt2-a", 3)).unwrap();
    i.commit().unwrap();
    let p = root.join("gt2/cars/gt2-a.ovf");
    let mut b = std::fs::read(&p).unwrap();
    b[0x100] ^= 0xFF;
    std::fs::write(&p, &b).unwrap();
    let v = Volume::open(&root.join("gt2")).unwrap();
    let k = Key {
        id: "gt2-a".into(),
        kind: 2,
        sub: 0,
    };
    let got = v.unpacked(&k).unwrap();
    assert!(got.is_err() || v.verify().is_err());
}

/// What a killed installer leaves: the lock and its note, no process holding the lock.
fn leave_stale_lock(dir: &Path, note: &LockNote) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(LOCK_NAME), b"").unwrap();
    std::fs::write(dir.join(NOTE_NAME), note_text(note)).unwrap();
}

#[test]
fn stale_lock_is_taken_over() {
    let root = tmp("stale");
    let dir = root.join("gt3");
    let whole = LockNote {
        whole: true,
        ids: vec![],
    };
    leave_stale_lock(&dir, &whole);
    let i = Installer::begin(&root, VolumeName::Gt3, Writer::Install, &whole).expect("a lock no one holds");
    i.put("cars/gt3-a.ovf", &car("gt3-a", 1)).unwrap();
    i.commit().unwrap();
    assert!(!dir.join(LOCK_NAME).exists() && !dir.join(NOTE_NAME).exists());
    assert_eq!(install_state(&dir).unwrap(), InstallState::Idle);
    Volume::open(&dir).unwrap();
}

#[test]
fn held_versus_incomplete() {
    let root = tmp("held");
    let dir = root.join("gtl");
    let note = LockNote {
        whole: false,
        ids: vec!["gtl-car-1".into()],
    };
    // a first install, committed
    let i = Installer::begin(&root, VolumeName::Gtl, Writer::Player, &note).unwrap();
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 1)).unwrap();
    i.commit().unwrap();

    // held: installing, readers open the old index
    let i = Installer::begin(&root, VolumeName::Gtl, Writer::Player, &note).unwrap();
    assert_eq!(install_state(&dir).unwrap(), InstallState::Installing(note.clone()));
    assert_eq!(lock_note(&dir).unwrap(), Some(note.clone()));
    Volume::open(&dir).expect("a volume being installed opens at its old index");
    // an installer that changed files and stopped before its commit leaves the volume incomplete
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 2)).unwrap();
    drop(i);
    assert!(dir.join(LOCK_NAME).exists());
    assert_eq!(
        install_state(&dir).unwrap(),
        InstallState::Incomplete(Some(note.clone()))
    );
    assert_eq!(lock_note(&dir).unwrap(), None, "no installer runs");
    let e = Volume::open(&dir).expect_err("install incomplete");
    assert_eq!(
        InstallIncomplete::of(&e).map(|i| i.note.clone()),
        Some(Some(note.clone()))
    );
    let o = Ovol::open(&root).unwrap();
    assert!(o.volumes.is_empty());
    assert_eq!(o.incomplete.len(), 1);
    assert_eq!(o.incomplete[0].dir, dir);

    // a killed installer (no note written yet) on another volume: incomplete with no note
    let gt1 = root.join("gt1");
    std::fs::create_dir_all(&gt1).unwrap();
    std::fs::write(gt1.join(LOCK_NAME), b"").unwrap();
    assert_eq!(install_state(&gt1).unwrap(), InstallState::Incomplete(None));
    assert!(InstallIncomplete::of(&Volume::open(&gt1).unwrap_err()).is_some());

    // the next install recovers
    let i = Installer::begin(&root, VolumeName::Gtl, Writer::Player, &note).unwrap();
    i.put("cars/gtl-car-1.ovf", &car("gtl-car-1", 2)).unwrap();
    i.commit().unwrap();
    assert_eq!(install_state(&dir).unwrap(), InstallState::Idle);
    let k = Key {
        id: "gtl-car-1".into(),
        kind: 2,
        sub: 0,
    };
    assert_eq!(Volume::open(&dir).unwrap().unpacked(&k).unwrap().unwrap()[0], 2);
}

#[test]
fn whole_commit_removes_unwritten_files() {
    let root = tmp("prune");
    let dir = root.join("gt1");
    let whole = LockNote {
        whole: true,
        ids: vec![],
    };
    let i = Installer::begin(&root, VolumeName::Gt1, Writer::Install, &whole).unwrap();
    i.put("cars/gt1-a.ovf", &car("gt1-a", 1)).unwrap();
    i.put("cars/gt1-b.ovf", &car("gt1-b", 1)).unwrap();
    i.commit().unwrap();
    // stray files: a foreign car, a renamed copy of one of the game's own (a key in two files), a leftover write
    std::fs::copy(dir.join("cars/gt1-a.ovf"), dir.join("cars/copy-of-a.ovf")).unwrap();
    let foreign = root.join("other");
    let f = Installer::begin(&foreign, VolumeName::Gt3, Writer::Install, &whole).unwrap();
    f.put("cars/gt3-x.ovf", &car("gt3-x", 5)).unwrap();
    f.commit().unwrap();
    std::fs::copy(foreign.join("gt3/cars/gt3-x.ovf"), dir.join("cars/gt3-x.ovf")).unwrap();
    std::fs::create_dir_all(dir.join("courses")).unwrap();
    std::fs::write(dir.join("courses/gt1-c.ovf.tmp"), b"half").unwrap();

    // a partial install keeps them (the copy makes its commit fail on the key in two files)
    let part = LockNote {
        whole: false,
        ids: vec!["gt1-b".into()],
    };
    let i = Installer::begin(&root, VolumeName::Gt1, Writer::Install, &part).unwrap();
    i.put("cars/gt1-b.ovf", &car("gt1-b", 1)).unwrap();
    assert!(i.commit().is_err(), "a key in two files");
    for p in ["cars/copy-of-a.ovf", "cars/gt3-x.ovf", "courses/gt1-c.ovf.tmp"] {
        assert!(dir.join(p).exists(), "{p} kept by a partial install");
    }

    // a whole install (taking over the lock the failed commit left) writes gt1-a only: everything else goes
    let i = Installer::begin(&root, VolumeName::Gt1, Writer::Install, &whole).unwrap();
    i.put("cars/gt1-a.ovf", &car("gt1-a", 1)).unwrap();
    let idx = i.commit().unwrap();
    assert_eq!(
        idx.files().iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
        ["cars/gt1-a.ovf"]
    );
    for p in [
        "cars/copy-of-a.ovf",
        "cars/gt3-x.ovf",
        "cars/gt1-b.ovf",
        "courses/gt1-c.ovf.tmp",
    ] {
        assert!(!dir.join(p).exists(), "{p} removed by a whole install");
    }
    assert_eq!(install_state(&dir).unwrap(), InstallState::Idle);
    Volume::open(&dir).unwrap().verify().unwrap();
}
