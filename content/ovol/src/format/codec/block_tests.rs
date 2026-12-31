use super::*;

#[derive(Codec, Debug, PartialEq)]
struct Mesh {
    name: String,
    #[codec(with = block)]
    positions: Vec<[f32; 3]>,
    #[codec(with = block_opt)]
    uvs: Option<Vec<[f32; 2]>>,
    #[codec(with = block)]
    indices: Vec<u16>,
    #[codec(with = palettes_block)]
    palettes: Vec<Vec<[u8; 4]>>,
}

fn mesh() -> Mesh {
    Mesh {
        name: "lod0".into(),
        positions: vec![[1.0, -0.0, 3.5], [f32::MIN_POSITIVE, 2.0, 1e9]],
        uvs: Some(vec![[0.5, 0.25]; 2]),
        indices: vec![0, 1, 1],
        palettes: vec![vec![[1, 2, 3, 4]; 3]; 2],
    }
}

#[test]
fn round_trip_aligned() {
    let m = mesh();
    let b = encode_blocks(&m).unwrap();
    assert_eq!(decode_blocks::<Mesh>(&b, "mesh").unwrap(), m);
    let meta = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    assert_eq!((4 + meta).next_multiple_of(BLOCK_ALIGN) % BLOCK_ALIGN, 0);
    assert_eq!(encode_blocks(&m).unwrap(), b, "deterministic");
}

#[test]
fn damage_is_an_error() {
    let b = encode_blocks(&mesh()).unwrap();
    for cut in [0, 3, 10, b.len() - 1] {
        assert!(decode_blocks::<Mesh>(&b[..cut], "mesh").is_err(), "cut {cut}");
    }
    let mut bad = mesh();
    bad.palettes[1].pop();
    assert!(encode_blocks(&bad).is_err());
}

#[derive(Codec, Debug, PartialEq)]
struct Before {
    name: String,
    #[codec(with = block)]
    positions: Vec<[f32; 3]>,
}

#[derive(Codec, Debug, PartialEq)]
struct After {
    name: String,
    #[codec(with = block)]
    positions: Vec<[f32; 3]>,
    #[codec(added)]
    marks: Vec<u32>,
    #[codec(added)]
    note: Option<String>,
}

/// A record written before its added fields reads them as their default; a new one round-trips.
#[test]
fn added_fields_read_old_records() {
    let old = Before {
        name: "a".into(),
        positions: vec![[1.0, 2.0, 3.0]],
    };
    let got = decode_blocks::<After>(&encode_blocks(&old).unwrap(), "old").unwrap();
    assert_eq!(
        got,
        After {
            name: "a".into(),
            positions: vec![[1.0, 2.0, 3.0]],
            marks: Vec::new(),
            note: None
        }
    );
    let new = After {
        marks: vec![7, 9],
        note: Some("n".into()),
        ..got
    };
    assert_eq!(
        decode_blocks::<After>(&encode_blocks(&new).unwrap(), "new").unwrap(),
        new
    );
    // a record cut inside an added field is still an error
    let b = encode_blocks(&new).unwrap();
    let meta = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    let mut cut = b[..4 + meta - 2].to_vec();
    cut[..4].copy_from_slice(&((meta - 2) as u32).to_le_bytes());
    cut.resize(cut.len().next_multiple_of(BLOCK_ALIGN), 0);
    cut.extend_from_slice(&b[(4 + meta).next_multiple_of(BLOCK_ALIGN)..]);
    assert!(decode_blocks::<After>(&cut, "cut").is_err());
}
