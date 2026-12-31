use super::*;

#[test]
fn names() {
    for ok in ["gt2-skyline-gtr-99", "gtl-car-17", "a_b", "gt2-a222n~aspec"] {
        assert!(valid_id(ok), "{ok}");
    }
    for bad in [
        "",
        "GT2-car",
        "a b",
        "a/b",
        "a.b",
        "con",
        "aux",
        "é",
        "abc~1",
        "abc~",
        &"x".repeat(MAX_NAME + 1),
    ] {
        assert!(!valid_id(bad), "{bad}");
    }
    assert!(valid_path("cars/gt2-skyline.ovf"));
    for bad in [
        "/cars/x.ovf",
        "cars//x.ovf",
        "cars/../x.ovf",
        "Cars/x.ovf",
        "cars/nul.ovf",
        "cars\\x.ovf",
    ] {
        assert!(!valid_path(bad), "{bad}");
    }
}
