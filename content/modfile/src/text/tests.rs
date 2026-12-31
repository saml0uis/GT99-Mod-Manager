#[test]
fn numbers_print_short() {
    let of = [421.400_000_000_000_03, 0.1 + 0.2, 1234.0, 0.5, -2.25, 1.0 / 3.0, 1e-12, 16_777_215.0, f64::from(0.1f32)].map(super::number);
    assert_eq!(of, ["421.4", "0.3", "1234", "0.5", "-2.25", "0.333333333", "0.000000000001", "16777215", "0.1"]);
}

use super::*;

#[test]
fn text_with_spaces_at_its_ends_comes_back() {
    for t in ["", " ", "  ", " a b ", "\ta", "a\\s", "a \\", "\\ ", "x\ny "] {
        let e = escape(t);
        assert_eq!(e.trim(), e, "{t:?}");
        assert!(!e.contains('\n'));
        assert_eq!(unescape(e.trim()), t, "{t:?} as {e:?}");
    }
    assert_eq!(escape("Bayside Blue"), "Bayside Blue");
}
use ovol::models::records::course::Light;
use ovol::models::records::spec::CarSpec;

#[test]
fn numbers_print_short_and_read_back() {
    assert_eq!(number(0.1), "0.1");
    assert_eq!(number(f64::from(0.1f32)), "0.1");
    assert_eq!(number(1560.0), "1560");
    assert_eq!(number(f64::from(1.999_997f32)), "1.999997");
    assert_eq!(number(0.1 + 0.2), "0.3");
    assert_eq!(number(-0.0), "-0");
    // Every f32 prints to text that parses to the same f32, and every f64 to one within a billionth of it.
    let mut s = 0x1234_5678u32;
    for _ in 0..20_000 {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let f = f32::from_bits(s);
        if f.is_finite() {
            assert_eq!(number(f64::from(f)).parse::<f32>().unwrap().to_bits(), f.to_bits());
        }
        let d = f64::from_bits(u64::from(s) << 32 | u64::from(s.rotate_left(7)));
        if d.is_finite() {
            let back = number(d).parse::<f64>().unwrap();
            assert!((back - d).abs() <= d.abs() * 1e-9, "{d} {back}");
        }
    }
}

#[test]
fn lines() {
    let l = Lines::parse(
        "# a comment\n\ngtl-specs 1 gt4-x\nname.en-US = Car #23 = fast\ncar.spec.body.mass_kg = 1560   # kg\n  # car.spec.aero.cd =\nstray words\n = 3\n",
    );
    assert_eq!(l.head, "gtl-specs 1 gt4-x");
    assert_eq!(l.lines.len(), 2);
    assert_eq!(l.lines[0].rest, "Car #23 = fast");
    assert_eq!((l.lines[1].no, plain(&l.lines[1].rest)), (5, "1560"));
    assert_eq!(l.stray, [(7, "stray words".to_string()), (8, "= 3".to_string())]);
}

#[test]
fn values_round_trip() {
    let cases = [
        (Leaf::Number, Value::Number(0.245)),
        (Leaf::Int, Value::Int(-3)),
        (Leaf::Bool, Value::Bool(true)),
        (Leaf::Text, Value::Text("Skyline #1 \\ two\nlines".into())),
        (Leaf::Enum(&["fr", "awd"]), Value::Text("awd".into())),
        (
            Leaf::List,
            Value::List(vec![Value::Number(3.827), Value::Number(2.36)]),
        ),
        (
            Leaf::List,
            Value::List(vec![
                Value::List(vec![Value::Number(1000.0), Value::Number(210.8)]),
                Value::List(vec![Value::Number(2000.0), Value::Number(274.6)]),
            ]),
        ),
        (Leaf::List, Value::List(Vec::new())),
    ];
    for (leaf, v) in cases {
        let t = show(&v);
        assert_eq!(read(leaf, &format!("{t}  ")).unwrap(), v, "{t}");
        if leaf != Leaf::Text {
            assert_eq!(read(leaf, &format!("{t}  # a note")).unwrap(), v, "{t}");
        }
    }
    assert_eq!(
        show(&Value::Curve(vec![[1000.0, 210.8], [2000.0, 274.6]])),
        "1000:210.8 2000:274.6"
    );
    assert_eq!(read(Leaf::Number, "12oo").unwrap_err(), "'12oo' is not a number");
    assert_eq!(read(Leaf::Number, "nan").unwrap_err(), "'nan' is not a number");
    assert_eq!(read(Leaf::Number, "1e999").unwrap_err(), "'1e999' is not a number");
    assert_eq!(read(Leaf::Number, "").unwrap_err(), "'' is not a number");
    assert_eq!(
        read(Leaf::Enum(&["fr", "ff", "awd"]), "AWD").unwrap_err(),
        "'AWD' is not one of fr ff awd"
    );
    assert!(read(Leaf::Int, "1.5").is_err());
    assert!(read(Leaf::List, "1 2 x").is_err());
    assert!(read(Leaf::List, &"1 ".repeat(5000)).is_err());
}

#[test]
fn a_typed_tenth_sets_an_f32_field() {
    // An f32 field refuses 0.1 as an f64; the text rule sets the nearest f32.
    let mut l = Light::default();
    let v = read(Leaf::List, "0.1 0.2 0.3").unwrap();
    assert!(l.set("toward", &v).is_err());
    set(&mut l, "toward", &v).unwrap();
    assert_eq!(l.toward, [0.1f32, 0.2, 0.3]);
    // An f64 field takes the f64 as typed.
    let mut s = CarSpec::default();
    set(&mut s, "body.front_weight", &read(Leaf::Number, "0.1").unwrap()).unwrap();
    assert_eq!(s.body.front_weight, Some(0.1f64));
    // A wrong kind keeps the setter's own error.
    assert!(set(&mut s, "body.front_weight", &Value::Text("x".into())).is_err());
    assert!(set(&mut s, "body.no_such", &Value::Number(1.0)).is_err());
}
