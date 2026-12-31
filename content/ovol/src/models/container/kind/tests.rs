use super::*;

#[test]
fn tags_unique_sorted_ascii_and_round_trip() {
    assert!(
        Kind::ALL.windows(2).all(|w| w[0].tag() < w[1].tag()),
        "ALL in tag order, no duplicates"
    );
    for k in Kind::ALL {
        assert!(k.tag().to_be_bytes().iter().all(u8::is_ascii_alphanumeric), "{k:?}");
        assert_eq!(Kind::from_tag(k.tag()), Some(k));
        let want = match k {
            Kind::Course => 2,
            Kind::Gt2Classic => 5,
            _ => 1,
        };
        assert_eq!(k.version(), want);
    }
    assert_eq!(Kind::from_tag(tag(*b"OVcf")), None, "conformance is not a v2 kind");
    assert_eq!(Kind::Car.tag(), u32::from_be_bytes(*b"OVca"), "the tags as stored");
}
