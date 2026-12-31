use super::*;
use crate::compression::stored;
use crate::format::file::{file_bytes, parse_file_header, parse_toc};
use crate::format::lock::{note_text, parse_note};
use crate::models::container::file::{Contents, FILE_HEADER};
use crate::models::container::volume::LockNote;

fn key(id: &str, kind: u32, sub: u32) -> Key {
    Key {
        id: id.into(),
        kind,
        sub,
    }
}

fn contents() -> Contents {
    let mut c = Contents::new();
    c.insert(key("gt2-car-b", 2, 0), stored(&vec![7; 3000], 1, 3).unwrap());
    c.insert(key("gt2-car-a", 1, 0), stored(b"same", 1, 3).unwrap());
    c.insert(key("gt2-car-a", 1, 1), stored(b"same", 1, 3).unwrap());
    c
}

#[test]
fn file_reads_back() {
    let b = file_bytes(&contents(), 5).unwrap();
    let h = parse_file_header(&b[..FILE_HEADER], b.len() as u64).unwrap();
    assert_eq!(h.generation, 5);
    let toc = parse_toc(&b[h.toc_offset as usize..], &h).unwrap();
    assert_eq!(
        toc.iter().map(|e| (e.key.id.as_str(), e.key.sub)).collect::<Vec<_>>(),
        [("gt2-car-a", 0), ("gt2-car-a", 1), ("gt2-car-b", 0)]
    );
    assert_eq!(toc[0].offset, toc[1].offset, "same bytes stored once");
    assert!(
        toc.iter()
            .all(|e| crate::format::xxh3(&b[e.offset as usize..(e.offset + e.len) as usize]) == e.xxh3)
    );
    let mut bad = contents();
    bad.insert(key("Bad", 1, 0), stored(b"x", 1, 3).unwrap());
    assert!(file_bytes(&bad, 1).is_err(), "IDs are checked");
    let mut cut = b.clone();
    let last = cut.len() - 1;
    cut[last] ^= 1;
    assert!(parse_toc(&cut[h.toc_offset as usize..], &h).is_err(), "TOC check");
}

#[test]
fn index_in_place() {
    let b = file_bytes(&contents(), 1).unwrap();
    let h = parse_file_header(&b[..FILE_HEADER], b.len() as u64).unwrap();
    let toc = parse_toc(&b[h.toc_offset as usize..], &h).unwrap();
    let files = vec![FileRec {
        path: "cars/gt2-car-a.ovf".into(),
        size: b.len() as u64,
        generation: 1,
        sha256: [1; 32],
    }];
    let entries: Vec<(Entry, u32)> = toc.into_iter().map(|e| (e, 0)).collect();
    let bytes = index_bytes(&files, &entries, 9).unwrap();
    let idx = IndexBuf::parse(bytes.clone()).unwrap();
    assert_eq!((idx.len(), idx.ids(), idx.generation()), (3, 2, 9));
    assert_eq!(idx.id_number("gt2-car-b"), Some(1));
    assert_eq!(idx.entry(&idx.find(&key("gt2-car-a", 1, 1)).unwrap()), entries[1].0);
    assert!(idx.find(&key("gt2-car-a", 1, 2)).is_none());
    assert!(idx.find(&key("gt2-car-c", 1, 0)).is_none());
    assert_eq!(idx.rows_of("gt2-car-a").len(), 2);
    assert_eq!(idx.fresh_id("gt2-car").unwrap(), "gt2-car-1");
    assert_eq!(index_bytes(&files, &entries, 9).unwrap(), bytes, "deterministic");
    let mut bad = bytes;
    let last = bad.len() - 1;
    bad[last] ^= 1;
    assert!(IndexBuf::parse(bad).is_err());
    let mut twice = entries.clone();
    twice.push(entries[2].clone());
    assert!(index_bytes(&files, &twice, 1).is_err());
}

#[test]
fn lock_note() {
    for n in [
        LockNote {
            whole: true,
            ids: vec![],
        },
        LockNote {
            whole: false,
            ids: vec!["gtl-car-3".into(), "gt2-x".into()],
        },
    ] {
        assert_eq!(parse_note(&note_text(&n)).unwrap(), n);
    }
    assert!(parse_note("ovol-lock 2\nid Bad\n").is_err());
    assert!(parse_note("hello").is_err());
}
