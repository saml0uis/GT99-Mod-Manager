use super::*;

fn def(ty: ValueType) -> FieldDef {
    FieldDef {
        name: "x".into(),
        scope: Scope::Car,
        ty,
        values: vec!["a".into(), "b".into()],
        open: false,
        unit: None,
        min: Some(0.0),
        max: Some(10.0),
        description: String::new(),
    }
}

#[test]
fn fits() {
    assert!(def(ValueType::Number).fits(&Value::Number(5.0)));
    assert!(!def(ValueType::Number).fits(&Value::Number(11.0)));
    assert!(!def(ValueType::Number).fits(&Value::Number(f64::NAN)));
    assert!(def(ValueType::Enum).fits(&Value::Text("a".into())));
    assert!(!def(ValueType::Enum).fits(&Value::Text("c".into())));
    let tags = Value::List(vec![Value::Text("a".into()), Value::Text("z".into())]);
    assert!(!def(ValueType::Tags).fits(&tags));
    let mut open = def(ValueType::Tags);
    open.open = true;
    assert!(open.fits(&tags));
    assert!(!def(ValueType::Text).fits(&Value::Bool(true)));
}
