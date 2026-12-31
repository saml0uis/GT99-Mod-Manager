use super::*;
use crate::compression::stored;
use crate::format::codec::encode_blocks;
use crate::io::{Installer, Writer};
use crate::models::container::file::Contents;
use crate::models::container::header::LEVEL_PLAY;
use crate::models::container::volume::LockNote;
use crate::models::records::catalog::{CATALOG_FILE, CATALOG_ID, Catalog};
use crate::models::records::codes::Codes;
use crate::models::records::meta::Makers;
use crate::models::records::tree;

fn key(id: &str, kind: Kind) -> Key {
    Key {
        id: id.into(),
        kind: kind.tag(),
        sub: 0,
    }
}

fn put(root: &Path, vol: VolumeName, file: &str, entries: &[(Key, Vec<u8>, u32)]) {
    let i = Installer::begin(root, vol, Writer::Install, &LockNote::default()).unwrap();
    let mut c = Contents::new();
    for (k, b, version) in entries {
        c.insert(k.clone(), stored(b, *version, LEVEL_PLAY).unwrap());
    }
    i.put(file, &c).unwrap();
    i.commit().unwrap();
}

#[test]
fn shared_opens_once_until_an_install_commits() {
    let root = std::env::temp_dir().join(format!("ovol2-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let codes = encode_blocks(&Codes::default()).unwrap();
    let v = Kind::Codes.version();
    put(
        &root,
        VolumeName::Gtl,
        "codes.ovf",
        &[(key("a", Kind::Codes), codes.clone(), v)],
    );
    let a = Ovol::shared(&root).unwrap();
    let b = Ovol::shared(&root).unwrap();
    assert!(Arc::ptr_eq(&a, &b));
    let before = Ovol::stamp(&root);
    // a second commit writes the index again: a new open, which sees the new key
    put(&root, VolumeName::Gtl, "more.ovf", &[(key("b", Kind::Codes), codes, v)]);
    assert_ne!(Ovol::stamp(&root), before);
    let c = Ovol::shared(&root).unwrap();
    assert!(!Arc::ptr_eq(&a, &c));
    assert!(c.which(&key("b", Kind::Codes)).is_some());
    assert!(a.which(&key("b", Kind::Codes)).is_none());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn typed_read_checks_kind_and_version() {
    let root = std::env::temp_dir().join(format!("ovol2-typed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let codes = encode_blocks(&Codes::default()).unwrap();
    let v = Kind::Codes.version();
    put(
        &root,
        VolumeName::Gtl,
        "codes.ovf",
        &[
            (key("game-codes", Kind::Codes), codes.clone(), v),
            (key("newer-codes", Kind::Codes), codes, v + 1),
        ],
    );
    let catalog = encode_blocks(&Catalog::default()).unwrap();
    for vol in [VolumeName::Gt1, VolumeName::Gt2] {
        put(
            &root,
            vol,
            CATALOG_FILE,
            &[(key(CATALOG_ID, Kind::Catalog), catalog.clone(), Kind::Catalog.version())],
        );
    }
    let o = Ovol::open(&root).unwrap();
    let gtl = &o.volumes.iter().find(|(n, _)| *n == VolumeName::Gtl).unwrap().1;

    // match
    let k = key("game-codes", Kind::Codes);
    assert_eq!(gtl.read_record::<Codes>(&k).unwrap().unwrap(), Codes::default());
    assert_eq!(o.read_record::<Codes>(&k).unwrap().unwrap(), Codes::default());
    // no such key
    assert!(gtl.read_record::<Codes>(&key("none", Kind::Codes)).is_none());
    assert!(o.read_record::<Codes>(&key("none", Kind::Codes)).is_none());
    // wrong kind: the entry is codes, the type makers
    assert!(matches!(
        gtl.read_record::<Makers>(&k),
        Some(Err(RecordError::WrongKind { want: Kind::Makers, .. }))
    ));
    // a version with no reader
    let nk = key("newer-codes", Kind::Codes);
    let e = gtl.read_record::<Codes>(&nk).unwrap().unwrap_err();
    assert!(
        matches!(e, RecordError::Version { kind: Kind::Codes, stored, reads } if stored == v + 1 && reads == v),
        "{e}"
    );
    // the viewers' path refuses it too
    let row = gtl.find(&nk).unwrap();
    let u = gtl.unpacked(&nk).unwrap().unwrap();
    assert!(matches!(
        tree(Kind::Codes, row.kind_version, &u),
        Some(Err(RecordError::Version { .. }))
    ));
    assert!(matches!(tree(Kind::Codes, v, &u), Some(Ok(_))));
    // the whole volume: both read, the newer one an error
    let (counts, errors) = gtl.verify_records();
    assert_eq!(counts, BTreeMap::from([(Kind::Codes, 2)]));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].0, nk);

    // the catalog: never the first volume's copy at the OVol level; each volume's from read_each
    let ck = key(CATALOG_ID, Kind::Catalog);
    assert!(matches!(
        o.read_record::<Catalog>(&ck),
        Some(Err(RecordError::PerVolume { .. }))
    ));
    let each = o.read_each::<Catalog>(&ck);
    assert_eq!(
        each.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        vec![VolumeName::Gt1, VolumeName::Gt2]
    );
    assert!(
        each.iter()
            .all(|(_, r)| r.as_ref().is_ok_and(|c| *c == Catalog::default()))
    );
    std::fs::remove_dir_all(&root).unwrap();
}
