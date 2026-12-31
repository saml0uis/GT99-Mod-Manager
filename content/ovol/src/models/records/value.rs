//! The one flexible value type: a field's value, a part's setting or an operation's operand.

use crate::format::codec::Codec;

/// A typed value. A field's definition says which variant it takes.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum Value {
    /// A real number (a unit, when it has one, is in the definition).
    Number(f64),
    /// A whole number.
    Int(i64),
    /// Yes or no.
    Bool(bool),
    /// Text: free text, an enum value or a content ID.
    Text(String),
    /// A list (a tag set: texts, sorted, unique).
    List(Vec<Value>),
    /// A curve: (x, y) points.
    Curve(Vec<[f64; 2]>),
}

/// A value's type, as a definition names it.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ValueType {
    /// Free text.
    Text = 0,
    /// A number, with an optional unit and range.
    Number = 1,
    /// Yes or no.
    Bool = 2,
    /// One of the definition's values.
    Enum = 3,
    /// A set of tags: the definition's values, and others when it is open.
    Tags = 4,
    /// A whole number, with an optional range.
    Int = 5,
    /// A curve.
    Curve = 6,
}

/// What a field applies to.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Scope {
    /// Cars.
    Car = 0,
    /// Courses.
    Course = 1,
}

/// A field's definition: its name, type and allowed values.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct FieldDef {
    /// The name: lowercase `a-z 0-9 _`, permanent.
    pub name: String,
    /// What it applies to.
    pub scope: Scope,
    /// The value's type.
    pub ty: ValueType,
    /// The allowed values (enum, tags).
    pub values: Vec<String>,
    /// Tags outside `values` are allowed.
    pub open: bool,
    /// The unit (number).
    pub unit: Option<String>,
    /// The smallest value allowed (number, int).
    pub min: Option<f64>,
    /// The largest value allowed (number, int).
    pub max: Option<f64>,
    /// What it means.
    pub description: String,
}

impl FieldDef {
    /// Whether `v` fits this definition.
    pub fn fits(&self, v: &Value) -> bool {
        let in_range = |x: f64| self.min.is_none_or(|m| x >= m) && self.max.is_none_or(|m| x <= m);
        match (self.ty, v) {
            (ValueType::Text, Value::Text(_)) => true,
            (ValueType::Number, Value::Number(x)) => x.is_finite() && in_range(*x),
            (ValueType::Int, Value::Int(x)) => in_range(*x as f64),
            (ValueType::Bool, Value::Bool(_)) => true,
            (ValueType::Enum, Value::Text(t)) => self.values.iter().any(|x| x == t),
            (ValueType::Tags, Value::List(l)) => l.iter().all(|x| match x {
                Value::Text(t) => self.open || self.values.iter().any(|y| y == t),
                _ => false,
            }),
            (ValueType::Curve, Value::Curve(_)) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
