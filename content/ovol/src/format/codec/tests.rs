use super::*;

#[test]
fn layouts() {
    let mut e = Enc::default();
    (-2i8, 1.5f32, Some(3u16)).encode(&mut e).unwrap();
    "ab".to_string().encode(&mut e).unwrap();
    vec![[1u8, 2], [3, 4]].encode(&mut e).unwrap();
    true.encode(&mut e).unwrap();
    let want: Vec<u8> = [
        &[0xfe][..],
        &1.5f32.to_le_bytes(),
        &[1, 3, 0],
        &[2, 0, 0, 0, b'a', b'b'],
        &[2, 0, 0, 0, 1, 2, 3, 4],
        &[1],
    ]
    .concat();
    assert_eq!(e.buf, want);
    let mut d = Dec::new(&want);
    assert_eq!(<(i8, f32, Option<u16>)>::decode(&mut d).unwrap(), (-2, 1.5, Some(3)));
    assert_eq!(String::decode(&mut d).unwrap(), "ab");
    assert_eq!(Vec::<[u8; 2]>::decode(&mut d).unwrap(), vec![[1, 2], [3, 4]]);
    assert!(bool::decode(&mut d).unwrap());
    assert!(d.at_end());
}

#[test]
fn damage_is_an_error() {
    assert!(decode_record::<u32>(&[1, 2], "x").is_err());
    assert!(decode_record::<u8>(&[1, 2], "x").is_err());
    assert!(decode_record::<bool>(&[2], "x").is_err());
    assert!(decode_record::<Option<u8>>(&[7, 0], "x").is_err());
    assert!(decode_record::<String>(&[1, 0, 0, 0, 0xff], "x").is_err());
    assert!(decode_record::<Vec<u8>>(&[0xff, 0xff, 0xff, 0xff], "x").is_err());
}
