use super::super::{as_is, pack, store, store_many};
use super::*;
use crate::models::container::header::{CHUNK, LEVEL_PLAY};

fn data(n: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 7919) % 251) as u8 ^ (i / 1000) as u8).collect()
}

fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

#[test]
fn round_trips_and_the_five_percent_rule() {
    for n in [0, 1, 100, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK + 17] {
        let d = data(n);
        let e = store(&d, LEVEL_PLAY).unwrap();
        assert_eq!(unpack(&e).unwrap(), d, "n {n}");
        let h = header(&e).unwrap();
        if n == 0 {
            assert_eq!(h.storage, Storage::AsIs, "empty is stored as is (Q1)");
        }
        if n >= CHUNK {
            assert_eq!(h.storage, Storage::Zstd, "n {n}: a repeating pattern packs");
        }
        assert_eq!(unpack(&pack(&d, LEVEL_PLAY).unwrap()).unwrap(), d);
        assert_eq!(unpack(&as_is(&d).unwrap()).unwrap(), d);
    }
    let r = noise(CHUNK + 5);
    assert_eq!(
        header(&store(&r, LEVEL_PLAY).unwrap()).unwrap().storage,
        Storage::AsIs,
        "noise is kept as is"
    );
}

#[test]
fn pool_gives_the_same_bytes() {
    let inputs: Vec<Vec<u8>> = vec![data(0), data(10), data(3 * CHUNK + 17), noise(5000), data(CHUNK)];
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    let one: Vec<Vec<u8>> = refs.iter().map(|d| store(d, LEVEL_PLAY).unwrap()).collect();
    for t in [1, 2, 7] {
        assert_eq!(store_many(&refs, LEVEL_PLAY, t).unwrap(), one, "threads {t}");
    }
}

#[test]
fn ranges_read_only_their_chunks() {
    let d = data(3 * CHUNK + 17);
    for e in [pack(&d, LEVEL_PLAY).unwrap(), as_is(&d).unwrap()] {
        for (a, b) in [
            (0, 10),
            (CHUNK - 5, CHUNK + 5),
            (2 * CHUNK, 3 * CHUNK + 17),
            (100, 100),
            (3 * CHUNK, 9 * CHUNK),
        ] {
            let mut reads = 0usize;
            let mut rd = |o: u64, l: usize| {
                reads += l;
                e.get(o as usize..o as usize + l)
                    .map(<[u8]>::to_vec)
                    .ok_or_else(|| std::io::Error::other("past"))
            };
            assert_eq!(
                unpack_range(&mut rd, e.len(), a..b).unwrap(),
                d[a.min(d.len())..b.min(d.len())],
                "{a}..{b}"
            );
            assert!(reads < e.len() || b - a > CHUNK, "{a}..{b} read {reads} of {}", e.len());
        }
    }
}

#[test]
fn damage_is_an_error() {
    let e = pack(&data(CHUNK + 5), LEVEL_PLAY).unwrap();
    assert!(unpack(&e[..e.len() - 3]).is_err());
    assert!(unpack(b"nope").is_err());
    let mut bad = e.clone();
    bad[4] = 7;
    assert!(unpack(&bad).is_err());
    let mut bad = e;
    bad[0x0C] = 1;
    assert!(unpack(&bad).is_err(), "a dictionary is refused");
    let mut a = as_is(b"abc").unwrap();
    a.push(0);
    assert!(unpack(&a).is_err(), "bytes after an entry stored as is");
}
