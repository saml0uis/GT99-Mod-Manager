//! Layers of YAML files: one file's fields merged over the defaults of others, read as one document.
//!
//! [`tree`] reads a file into a [`Tree`] with [`crate::yaml`]'s strict reader. [`merge`] lays the trees over each
//! other, the first layer lowest:
//!
//! * two maps merge key by key, to any depth;
//! * a list or a plain value in the later layer replaces the earlier value whole (a null too: `~` drops a default
//!   where the schema lets the field be left out);
//! * a key keeps the place of its first appearance; a later layer's new keys follow in its own order.
//!
//! There are no expressions. The result ([`Merged`]) is one YAML text, read into a typed schema with
//! [`Merged::read`]. It knows the file, line and column each of its values was written at, so an error names the
//! layer the bad value came from ([`Merged::error`]).

use std::fmt::Write as _;

use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::yaml::{self, Spanned};

/// Where a value is written: the layer (its place in [`merge`]'s list), the line and the column, both from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct At {
    layer: usize,
    line: u64,
    column: u64,
}

impl At {
    fn of<T>(s: &Spanned<T>) -> At {
        At { layer: 0, line: s.referenced.line(), column: s.referenced.column() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Map(Vec<Entry>),
    List(Vec<(At, Node)>),
    /// A plain value, as the merged text writes it.
    Scalar(String),
}

/// One field of a map: the key and its value, with where each is written.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    key: String,
    key_at: At,
    at: At,
    value: Node,
}

/// A value as the reader gives it, before its text is taken from the file.
enum Raw {
    Map(Vec<(Spanned<String>, Spanned<Raw>)>),
    List(Vec<Spanned<Raw>>),
    /// A plain value: how to write it when the file's own text cannot be used.
    Scalar(String),
}

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Raw;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a value, a list or a map")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Raw, A::Error> {
                let mut all = Vec::new();
                while let Some(e) = m.next_entry::<Spanned<String>, Spanned<Raw>>()? {
                    all.push(e);
                }
                Ok(Raw::Map(all))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Raw, A::Error> {
                let mut all = Vec::new();
                while let Some(e) = s.next_element::<Spanned<Raw>>()? {
                    all.push(e);
                }
                Ok(Raw::List(all))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Raw, E> {
                Ok(Raw::Scalar(v.to_string()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Raw, E> {
                Ok(Raw::Scalar(v.to_string()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Raw, E> {
                Ok(Raw::Scalar(v.to_string()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Raw, E> {
                Ok(Raw::Scalar(format!("{v:?}")))
            }
            fn visit_str<E>(self, v: &str) -> Result<Raw, E> {
                Ok(Raw::Scalar(quoted(v)))
            }
            fn visit_unit<E>(self) -> Result<Raw, E> {
                Ok(Raw::Scalar("~".to_string()))
            }
        }
        d.deserialize_any(Any)
    }
}

/// `v` as a double-quoted YAML text.
fn quoted(v: &str) -> String {
    let mut s = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            '\r' => s.push_str("\\r"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}') => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// A key as the merged text writes it.
fn key_text(key: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let dashes = key.starts_with('-') || key.bytes().all(|b| b == b'-');
    if !key.is_empty() && key.bytes().all(plain) && !dashes { key.to_string() } else { quoted(key) }
}

/// The node of `raw`. A plain value on one line keeps the text `text` writes it with (quotes too), so the schema
/// reads it as it reads the file; one over several lines is written again in double quotes.
fn node(text: &str, raw: Spanned<Raw>) -> Node {
    let span = raw.referenced.span();
    match raw.value {
        Raw::Map(all) => Node::Map(
            all.into_iter()
                .map(|(k, v)| Entry { key_at: At::of(&k), key: k.value, at: At::of(&v), value: node(text, v) })
                .collect(),
        ),
        Raw::List(all) => Node::List(all.into_iter().map(|v| (At::of(&v), node(text, v))).collect()),
        Raw::Scalar(again) => {
            let own = span.byte_offset().zip(span.byte_len()).and_then(|(from, len)| {
                let from = usize::try_from(from).ok()?;
                text.get(from..from.checked_add(usize::try_from(len).ok()?)?)
            });
            match own {
                Some(own) if !own.is_empty() && !own.contains(['\n', '\r']) => Node::Scalar(own.to_string()),
                _ => Node::Scalar(again),
            }
        }
    }
}

/// One file's document: a map of fields.
#[derive(Clone, Debug)]
pub(crate) struct Tree {
    fields: Vec<Entry>,
}

/// A field taken out of a [`Tree`], with the line and column its value is written at.
#[derive(Debug)]
pub(crate) struct Taken {
    pub line: u64,
    pub column: u64,
    value: Node,
}

impl Taken {
    /// The value's text as the file writes it (None: a list or a map).
    pub(crate) fn text(&self) -> Option<&str> {
        match &self.value {
            Node::Scalar(t) => Some(t),
            _ => None,
        }
    }

    /// The value as a document of its own (None: not a map). The lines and columns stay the file's.
    pub(crate) fn into_tree(self) -> Option<Tree> {
        match self.value {
            Node::Map(fields) => Some(Tree { fields }),
            _ => None,
        }
    }
}

impl Tree {
    /// Takes the field `key` out (None: the document has no such field).
    pub(crate) fn take(&mut self, key: &str) -> Option<Taken> {
        let k = self.fields.iter().position(|e| e.key == key)?;
        let e = self.fields.remove(k);
        Some(Taken { line: e.at.line, column: e.at.column, value: e.value })
    }

    /// Where the field `key` is written, its line and column (None: the document has no such field).
    pub(crate) fn find(&self, key: &str) -> Option<(u64, u64)> {
        self.fields.iter().find(|e| e.key == key).map(|e| (e.key_at.line, e.key_at.column))
    }
}

/// Reads YAML `text` into a [`Tree`]; `name` is the file the errors name. The document must be a map.
pub(crate) fn tree(name: &str, text: &str) -> Result<Tree, yaml::Error> {
    let raw: Spanned<Raw> = yaml::from_str(name, text)?;
    let at = At::of(&raw);
    match node(text, raw) {
        Node::Map(fields) => Ok(Tree { fields }),
        _ => Err(yaml::Error {
            file: name.into(),
            line: at.line,
            column: at.column,
            message: "not a map of fields".to_string(),
        }),
    }
}

/// One layer of a merge: the file as the errors name it, what the layer is (`the league's values`) and its fields.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layer<'a> {
    pub file: &'a str,
    pub what: &'a str,
    pub tree: &'a Tree,
}

fn stamp(node: &mut Node, layer: usize) {
    match node {
        Node::Map(all) => {
            for e in all {
                (e.key_at.layer, e.at.layer) = (layer, layer);
                stamp(&mut e.value, layer);
            }
        }
        Node::List(all) => {
            for (at, n) in all {
                at.layer = layer;
                stamp(n, layer);
            }
        }
        Node::Scalar(_) => {}
    }
}

/// Lays the fields `over` on `under`.
fn lay(under: &mut Vec<Entry>, over: Vec<Entry>) {
    for e in over {
        match under.iter_mut().find(|u| u.key == e.key) {
            None => under.push(e),
            Some(u) => {
                (u.key_at, u.at) = (e.key_at, e.at);
                match (&mut u.value, e.value) {
                    (Node::Map(a), Node::Map(b)) => lay(a, b),
                    (value, other) => *value = other,
                }
            }
        }
    }
}

/// The merged text as it is written, with where each part of it comes from.
#[derive(Default)]
struct Writer {
    text: String,
    line: u64,
    spots: Vec<(u64, u64, At)>,
}

impl Writer {
    /// Starts a line at `indent` spaces; the next part is at the column returned.
    fn start(&mut self, indent: usize) -> u64 {
        self.line += 1;
        self.text.extend(std::iter::repeat_n(' ', indent));
        indent as u64 + 1
    }

    /// Writes ` value` after a key or a dash at `column` that is `width` wide, or the value's lines under it.
    fn value(&mut self, column: u64, width: usize, at: At, value: &Node, indent: usize) {
        let own = match value {
            Node::Scalar(t) => t.as_str(),
            Node::Map(all) if all.is_empty() => "{}",
            Node::List(all) if all.is_empty() => "[]",
            Node::Map(all) => {
                self.text.push('\n');
                return self.map(all, indent + 2);
            }
            Node::List(all) => {
                self.text.push('\n');
                return self.list(all, at, indent + 2);
            }
        };
        self.spots.push((self.line, column + width as u64 + 1, at));
        let _ = writeln!(self.text, " {own}");
    }

    fn map(&mut self, all: &[Entry], indent: usize) {
        for e in all {
            let column = self.start(indent);
            self.spots.push((self.line, column, e.key_at));
            let key = key_text(&e.key);
            let _ = write!(self.text, "{key}:");
            self.value(column, key.chars().count() + 1, e.at, &e.value, indent);
        }
    }

    /// The list written at `at`.
    fn list(&mut self, all: &[(At, Node)], at: At, indent: usize) {
        for (k, (item, value)) in all.iter().enumerate() {
            let column = self.start(indent);
            self.spots.push((self.line, column, if k == 0 { at } else { *item }));
            self.text.push('-');
            self.value(column, 1, *item, value, indent);
        }
    }
}

/// Layers merged into one document.
#[derive(Clone, Debug)]
pub(crate) struct Merged {
    text: String,
    /// The line and column of each key, dash and value of `text`, in its order, and where the layers write it.
    spots: Vec<(u64, u64, At)>,
    /// Each layer's file and what the layer is.
    layers: Vec<(String, String)>,
}

/// Merges `layers`, the first lowest (see the module). The last layer is the file the result is read as.
pub(crate) fn merge(layers: &[Layer<'_>]) -> Merged {
    let mut fields: Vec<Entry> = Vec::new();
    for (k, l) in layers.iter().enumerate() {
        let mut own = Node::Map(l.tree.fields.clone());
        stamp(&mut own, k);
        if let Node::Map(own) = own {
            lay(&mut fields, own);
        }
    }
    let mut w = Writer::default();
    if fields.is_empty() {
        w.text.push_str("{}\n");
    }
    w.map(&fields, 0);
    let layers = layers.iter().map(|l| (l.file.to_string(), l.what.to_string())).collect();
    Merged { text: w.text, spots: w.spots, layers }
}

impl Merged {
    /// The merged document's YAML text.
    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The file, the line and the column that write what is at `line` and `column` of [`Merged::text`], as
    /// `file:line:column`, and what that layer is (empty for the last layer).
    pub(crate) fn place(&self, line: u64, column: u64) -> (String, &str) {
        let Some((last, _)) = self.layers.last() else { return (String::new(), "") };
        let before = self.spots.partition_point(|s| (s.0, s.1) <= (line, column));
        let Some(at) = before.checked_sub(1).map(|k| self.spots[k].2) else { return (last.clone(), "") };
        let (file, what) = &self.layers[at.layer];
        let what = if at.layer + 1 == self.layers.len() { "" } else { what.as_str() };
        (format!("{file}:{}:{}", at.line, at.column), what)
    }

    /// An error about what is at `line` and `column` of [`Merged::text`]: `file:line:column: what`, and for a
    /// value of an earlier layer the layer and the file it was read for.
    pub(crate) fn error(&self, line: u64, column: u64, what: impl std::fmt::Display) -> String {
        let (place, layer) = self.place(line, column);
        match self.layers.last() {
            Some((last, _)) if !layer.is_empty() => format!("{place}: {what} ({layer}, read for {last})"),
            _ => format!("{place}: {what}"),
        }
    }

    /// Reads the merged document into `T`. An error names the layer's file, line and column; a field that no
    /// layer has is the last file's error.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Result<T, String> {
        let last = self.layers.last().map_or("", |l| l.0.as_str());
        yaml::from_str(last, &self.text).map_err(|e| match (e.line, e.column) {
            (0, _) => e.to_string(),
            (1, 1) if e.message.starts_with("missing field") => format!("{last}:1:1: {}", e.message),
            _ => self.error(e.line, e.column, &e.message),
        })
    }
}

#[cfg(test)]
mod tests;
