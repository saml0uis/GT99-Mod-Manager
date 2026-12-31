use super::*;

#[test]
fn shapes() {
    assert_eq!(
        short_type("alloc::vec::Vec<ovol::models::records::event::Race>"),
        "Vec<Race>"
    );
    assert_eq!(short_type("core::option::Option<[f32; 3]>"), "Option<[f32; 3]>");
    let v: Vec<[u8; 2]> = vec![[1, 2], [3, 4]];
    match v.tree() {
        Node::Numbers { len, preview, .. } => {
            assert_eq!(len, 2);
            assert_eq!(preview, vec!["[1, 2]", "[3, 4]"]);
        }
        o => panic!("{o:?}"),
    }
    assert_eq!(None::<u8>.tree(), Node::Missing);
    assert_eq!(
        vec!["a".to_string()].tree(),
        Node::List(vec![Node::Scalar("\"a\"".into())])
    );
}
