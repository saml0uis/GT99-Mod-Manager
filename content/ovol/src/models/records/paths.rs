//! Field paths into the records (`#[derive(Paths)]`): every settable leaf a record type has, by dotted path
//! (`engine.rated.power_w`, `tires.0.size.width_m`, `gearbox.ratios.*` for a list's items), and a generic
//! [`Paths::set`] that writes a [`Value`] there.
//!
//! This is what a title's generated fill uses (generated readers only, no hand-written
//! per-title mapping): each layout field names its target path, the decode campaign's gate checks the path exists
//! here, and install code sets the decoded value through it. A path is the record's own field names, so renaming a
//! field breaks every layout that names it, loudly, instead of drifting.

use crate::format::Error;

pub use ovol_derive::Paths;

use super::value::Value;

/// What a leaf path holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// A real number.
    Number,
    /// A whole number (the type's range is checked on set).
    Int,
    /// A switch.
    Bool,
    /// Text.
    Text,
    /// One of the named values.
    Enum(&'static [&'static str]),
    /// A whole list (set from a list or a curve; its items also have paths, as `*`).
    List,
}

/// A type whose fields can be named by path and set from a [`Value`].
pub trait Paths: Sized {
    /// Adds every leaf path under `prefix` (a list's items as `*`).
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>);

    /// Sets the leaf at `path` (relative to this value; `""` is this value).
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error>;

    /// A value to fill in where an `Option` or a list has none yet, or an error for a type with no empty value.
    fn blank() -> Result<Self, Error>;

    /// The value at `path` (relative to this value; `""` is this value), as [`Paths::set`] takes it there (the
    /// path's getter; not named `get`, which would hide the lists' own `get` wherever this trait is in scope). None:
    /// no such path, nothing set there (an `Option` that is None, an index past a list), or a path that holds no
    /// single value (a struct).
    fn value(&self, path: &str) -> Option<Value>;

    /// Whether the whole type reads and sets as one value at `""`: a number, a name, or a list of such. A list of
    /// these is one leaf in [`Paths::leaves`]; any other list gives a leaf for each item's fields.
    fn whole() -> bool;

    /// Adds every leaf that holds a value, under `prefix`, with real indices (`tires.0.size.width_m`), in field
    /// order. Setting each on a blank value, in this order, gives this value again.
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>);

    /// A new value set at `path` from `v` (an enum overrides it to read its name).
    fn from_path(path: &str, v: &Value) -> Result<Self, Error> {
        let mut x = Self::blank()?;
        x.set(path, v)?;
        Ok(x)
    }
}

/// `prefix.name`, or `name` at the top.
pub fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}.{name}")
    }
}

/// The first segment of `path` and the rest.
pub fn split(path: &str) -> (&str, &str) {
    path.split_once('.').unwrap_or((path, ""))
}

fn leaf_only(path: &str) -> Result<(), Error> {
    if path.is_empty() {
        Ok(())
    } else {
        Err(Error(format!("path goes past a leaf at {path:?}")))
    }
}

fn number(v: &Value) -> Result<f64, Error> {
    match v {
        Value::Number(x) => Ok(*x),
        Value::Int(i) => Ok(*i as f64),
        o => Err(Error(format!("{o:?}: not a number"))),
    }
}

impl Paths for f64 {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        out.push((prefix.to_string(), Leaf::Number));
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        leaf_only(path)?;
        *self = number(v)?;
        Ok(())
    }
    fn blank() -> Result<Self, Error> {
        Ok(0.0)
    }
    fn value(&self, path: &str) -> Option<Value> {
        if !path.is_empty() {
            return None;
        }
        Some(Value::Number(*self))
    }
    fn whole() -> bool {
        true
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if let Some(v) = self.value("") {
            out.push((prefix.to_string(), v));
        }
    }
}

impl Paths for f32 {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        out.push((prefix.to_string(), Leaf::Number));
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        leaf_only(path)?;
        let x = number(v)?;
        let f = x as f32;
        if f64::from(f) != x {
            return Err(Error(format!("{x} is not exact as an f32")));
        }
        *self = f;
        Ok(())
    }
    fn blank() -> Result<Self, Error> {
        Ok(0.0)
    }
    fn value(&self, path: &str) -> Option<Value> {
        if !path.is_empty() {
            return None;
        }
        Some(Value::Number(f64::from(*self)))
    }
    fn whole() -> bool {
        true
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if let Some(v) = self.value("") {
            out.push((prefix.to_string(), v));
        }
    }
}

macro_rules! int_paths {
    ($($t:ty),*) => {$(
        impl Paths for $t {
            fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
                out.push((prefix.to_string(), Leaf::Int));
            }
            fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
                leaf_only(path)?;
                let i = match v {
                    Value::Int(i) => *i,
                    Value::Number(x) if x.fract() == 0.0 && x.abs() < 9.0e15 => *x as i64,
                    o => return Err(Error(format!("{o:?}: not a whole number"))),
                };
                *self = <$t>::try_from(i).map_err(|_| Error(format!("{i} out of range for {}", stringify!($t))))?;
                Ok(())
            }
            fn blank() -> Result<Self, Error> {
                Ok(0)
            }
            fn value(&self, path: &str) -> Option<Value> {
                if !path.is_empty() {
                    return None;
                }
                i64::try_from(*self).ok().map(Value::Int)
            }
            fn whole() -> bool {
                true
            }
            fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
                if let Some(v) = self.value("") {
                    out.push((prefix.to_string(), v));
                }
            }
        }
    )*};
}
int_paths!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Paths for bool {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        out.push((prefix.to_string(), Leaf::Bool));
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        leaf_only(path)?;
        *self = match v {
            Value::Bool(b) => *b,
            Value::Int(0) => false,
            Value::Int(1) => true,
            o => return Err(Error(format!("{o:?}: not a switch"))),
        };
        Ok(())
    }
    fn blank() -> Result<Self, Error> {
        Ok(false)
    }
    fn value(&self, path: &str) -> Option<Value> {
        if !path.is_empty() {
            return None;
        }
        Some(Value::Bool(*self))
    }
    fn whole() -> bool {
        true
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if let Some(v) = self.value("") {
            out.push((prefix.to_string(), v));
        }
    }
}

impl Paths for String {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        out.push((prefix.to_string(), Leaf::Text));
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        leaf_only(path)?;
        match v {
            Value::Text(t) => *self = t.clone(),
            o => return Err(Error(format!("{o:?}: not text"))),
        }
        Ok(())
    }
    fn blank() -> Result<Self, Error> {
        Ok(String::new())
    }
    fn value(&self, path: &str) -> Option<Value> {
        if !path.is_empty() {
            return None;
        }
        Some(Value::Text(self.clone()))
    }
    fn whole() -> bool {
        true
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if let Some(v) = self.value("") {
            out.push((prefix.to_string(), v));
        }
    }
}

impl<T: Paths> Paths for Option<T> {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        T::paths(prefix, out);
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        match self {
            Some(x) => x.set(path, v),
            None => {
                *self = Some(T::from_path(path, v)?);
                Ok(())
            }
        }
    }
    fn blank() -> Result<Self, Error> {
        Ok(None)
    }
    fn value(&self, path: &str) -> Option<Value> {
        self.as_ref()?.value(path)
    }
    fn whole() -> bool {
        false
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if let Some(x) = self {
            x.leaves(prefix, out);
        }
    }
}

impl<T: Paths, const N: usize> Paths for [T; N] {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        for i in 0..N {
            T::paths(&join(prefix, &i.to_string()), out);
        }
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        if path.is_empty() {
            let Value::List(items) = v else {
                return Err(Error(format!("{v:?}: not a list of {N}")));
            };
            if items.len() != N {
                return Err(Error(format!("{} items, not {N}", items.len())));
            }
            for (x, item) in self.iter_mut().zip(items) {
                x.set("", item)?;
            }
            return Ok(());
        }
        let (i, rest) = split(path);
        let i: usize = i.parse().map_err(|_| Error(format!("{i:?}: not an index")))?;
        self.get_mut(i)
            .ok_or(Error(format!("index {i} past {N}")))?
            .set(rest, v)
    }
    fn blank() -> Result<Self, Error> {
        let mut v = Vec::with_capacity(N);
        for _ in 0..N {
            v.push(T::blank()?);
        }
        v.try_into().map_err(|_| Error("array length".into()))
    }
    fn value(&self, path: &str) -> Option<Value> {
        if path.is_empty() {
            return self.iter().map(|x| x.value("")).collect::<Option<Vec<_>>>().map(Value::List);
        }
        let (i, rest) = split(path);
        self.as_slice().get(i.parse::<usize>().ok()?)?.value(rest)
    }
    fn whole() -> bool {
        T::whole()
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if T::whole() {
            if let Some(v) = self.value("") {
                out.push((prefix.to_string(), v));
            }
            return;
        }
        for (i, x) in self.iter().enumerate() {
            x.leaves(&join(prefix, &i.to_string()), out);
        }
    }
}

impl<T: Paths> Paths for Vec<T> {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        out.push((prefix.to_string(), Leaf::List));
        T::paths(&join(prefix, "*"), out);
    }
    /// `""` replaces the list from a [`Value::List`] (or a [`Value::Curve`], as pairs); `N...` sets item N, growing
    /// the list with blank items up to it.
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        if path.is_empty() {
            let items: Vec<Value> = match v {
                Value::List(items) => items.clone(),
                Value::Curve(points) => points
                    .iter()
                    .map(|p| Value::List(vec![Value::Number(p[0]), Value::Number(p[1])]))
                    .collect(),
                o => return Err(Error(format!("{o:?}: not a list"))),
            };
            *self = items.iter().map(|x| T::from_path("", x)).collect::<Result<_, _>>()?;
            return Ok(());
        }
        let (i, rest) = split(path);
        let i: usize = i.parse().map_err(|_| Error(format!("{i:?}: not an index")))?;
        if i > 4096 {
            return Err(Error(format!("index {i}: too far")));
        }
        while self.len() <= i {
            self.push(T::blank()?);
        }
        self[i].set(rest, v)
    }
    fn blank() -> Result<Self, Error> {
        Ok(Vec::new())
    }
    fn value(&self, path: &str) -> Option<Value> {
        if path.is_empty() {
            return self.iter().map(|x| x.value("")).collect::<Option<Vec<_>>>().map(Value::List);
        }
        let (i, rest) = split(path);
        self.as_slice().get(i.parse::<usize>().ok()?)?.value(rest)
    }
    fn whole() -> bool {
        T::whole()
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        if T::whole() {
            if let Some(v) = self.value("") {
                out.push((prefix.to_string(), v));
            }
            return;
        }
        for (i, x) in self.iter().enumerate() {
            x.leaves(&join(prefix, &i.to_string()), out);
        }
    }
}

impl<A: Paths, B: Paths> Paths for (A, B) {
    fn paths(prefix: &str, out: &mut Vec<(String, Leaf)>) {
        A::paths(&join(prefix, "0"), out);
        B::paths(&join(prefix, "1"), out);
    }
    fn set(&mut self, path: &str, v: &Value) -> Result<(), Error> {
        match split(path) {
            ("0", rest) => self.0.set(rest, v),
            ("1", rest) => self.1.set(rest, v),
            (o, _) => Err(Error(format!("a pair has no field {o:?}"))),
        }
    }
    fn blank() -> Result<Self, Error> {
        Ok((A::blank()?, B::blank()?))
    }
    fn value(&self, path: &str) -> Option<Value> {
        match split(path) {
            ("0", rest) => self.0.value(rest),
            ("1", rest) => self.1.value(rest),
            _ => None,
        }
    }
    fn whole() -> bool {
        false
    }
    fn leaves(&self, prefix: &str, out: &mut Vec<(String, Value)>) {
        self.0.leaves(&join(prefix, "0"), out);
        self.1.leaves(&join(prefix, "1"), out);
    }
}

/// Whether `path` (indices as numbers) is one of `known` (list items as `*`).
pub fn known(path: &str, known: &[(String, Leaf)]) -> Option<Leaf> {
    let segs: Vec<&str> = path.split('.').collect();
    known.iter().find_map(|(k, leaf)| {
        let ks: Vec<&str> = k.split('.').collect();
        let same = ks.len() == segs.len()
            && ks
                .iter()
                .zip(&segs)
                .all(|(a, b)| a == b || (*a == "*" && b.parse::<usize>().is_ok()));
        same.then_some(*leaf)
    })
}

/// Every path a layout field can fill, with what it holds: `car.` (the car's description and spec), `course.`
/// (the course head's scalar settings and scene) and `physics.` (the physics record's scalar settings). Geometry and
/// streams are not path-filled (a title's install code builds them whole). A layout may also name `title.<...>`:
/// data the title's own code keeps, which fills no shared record.
pub fn registry() -> Vec<(String, Leaf)> {
    let mut out = Vec::new();
    <super::car::Car as Paths>::paths("car", &mut out);
    <super::course::Course as Paths>::paths("course", &mut out);
    <super::course::Physics as Paths>::paths("physics", &mut out);
    out
}

/// Where a title's fill writes: the item's shared records (by the path's first segment) and the title's own data
/// (`title.<...>`). A path into a record the sink does not hold is an error.
pub struct Sink<'a> {
    /// The car's spec being filled (`car.spec.<...>`).
    pub spec: Option<&'a mut super::spec::CarSpec>,
    /// The car's description being filled (`car.description.<...>`).
    pub description: Option<&'a mut super::car::Description>,
    /// The course head being filled (`course.<...>`).
    pub course: Option<&'a mut super::course::Course>,
    /// The physics being filled (`physics.<...>`).
    pub physics: Option<&'a mut super::course::Physics>,
    /// The car's title facts being filled (`car.facts.<...>`); the caller takes them after the fill.
    pub facts: super::car::CarFacts,
    /// The title's own data by path.
    pub title: std::collections::BTreeMap<String, Value>,
}

impl Sink<'_> {
    /// A sink for a car's spec and description.
    pub fn car<'b>(spec: &'b mut super::spec::CarSpec, description: &'b mut super::car::Description) -> Sink<'b> {
        Sink {
            spec: Some(spec),
            description: Some(description),
            course: None,
            physics: None,
            facts: Default::default(),
            title: Default::default(),
        }
    }

    /// A sink for a course head and its physics.
    pub fn course<'b>(course: &'b mut super::course::Course, physics: &'b mut super::course::Physics) -> Sink<'b> {
        Sink {
            spec: None,
            description: None,
            course: Some(course),
            physics: Some(physics),
            facts: Default::default(),
            title: Default::default(),
        }
    }

    /// Writes `v` at `path`.
    pub fn set(&mut self, path: &str, v: Value) -> Result<(), Error> {
        let (head, rest) = split(path);
        let missing = || Error(format!("{path}: no {head} record to fill"));
        match head {
            "car" => match split(rest) {
                ("spec", p) => self.spec.as_deref_mut().ok_or_else(missing)?.set(p, &v),
                ("description", p) => self.description.as_deref_mut().ok_or_else(missing)?.set(p, &v),
                ("facts", p) if self.spec.is_some() => self.facts.set(p, &v),
                (o, _) => Err(Error(format!("{path}: car has no fillable part {o:?}"))),
            },
            "course" => self.course.as_deref_mut().ok_or_else(missing)?.set(rest, &v),
            "physics" => self.physics.as_deref_mut().ok_or_else(missing)?.set(rest, &v),
            "title" => {
                self.title.insert(rest.to_string(), v);
                Ok(())
            }
            o => Err(Error(format!("{path}: {o:?} is not a record"))),
        }
    }
}

#[cfg(test)]
mod tests;
