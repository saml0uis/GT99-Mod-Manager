use super::*;
use crate::models::records::material::{Blend, Wrap};
use crate::models::records::texture::BcFormat;

#[test]
fn stored_tags() {
    assert_eq!(encode_record(&BcFormat::Bc7).unwrap(), [7]);
    assert_eq!(encode_record(&Blend::AddQuarter).unwrap(), [4]);
    assert_eq!(encode_record(&[Wrap::Mirror, Wrap::Clamp]).unwrap(), [2, 0]);
    assert!(decode_record::<BcFormat>(&[2], "x").is_err());
}
