//! The plain line files of a mod folder (`specs.txt`, `paints.txt`, `track.txt`, `mod.txt`): one `name = value`
//! a line, `#` for comments, and how a value is printed and read.
//!
//! * A number is printed with the shortest text that reads back as the same number: as an `f32` when the value is
//!   exact as one (`0.1`, not `0.10000000149011612`), else as an `f64`.
//! * A list is its items with spaces between; an item that is itself a list (a curve's point) has `:` between its
//!   numbers (`1000:210.8 2000:274.6`).
//! * Text runs to the end of the line (a `#` in a name is part of the name); `\n` and `\\` stand for a line break
//!   and a backslash.
//! * A changed number is set as typed; when the field is an `f32` and refuses it (`0.1` is not exact as one), the
//!   nearest `f32` is set instead ([`set`]).

use ovol::models::records::paths::{Leaf, Paths};
use ovol::models::records::value::Value;

/// One `name = value` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// Its number in the file, from 1.
    pub no: usize,
    /// The name, trimmed.
    pub name: String,
    /// Everything after the first `=`, trimmed, comment and all (what kind of value it is decides where a comment
    /// starts: [`plain`]).
    pub rest: String,
}

/// A parsed line file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lines {
    /// The first line that is not a comment or empty (`gtl-specs 1 gt4-niss0034`), trimmed.
    pub head: String,
    /// The `name = value` lines after it, in file order.
    pub lines: Vec<Line>,
    /// Lines that are neither: (number, text).
    pub stray: Vec<(usize, String)>,
}

impl Lines {
    /// Parses `text`. Nothing is refused here; `stray` holds what did not read.
    pub(crate) fn parse(text: &str) -> Lines {
        let mut out = Lines::default();
        let mut seen_head = false;
        for (k, raw) in text.lines().enumerate() {
            let t = raw.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if !seen_head {
                seen_head = true;
                out.head = t.to_string();
                continue;
            }
            match t.split_once('=') {
                Some((name, rest)) if !name.trim().is_empty() => out.lines.push(Line {
                    no: k + 1,
                    name: name.trim().to_string(),
                    rest: rest.trim().to_string(),
                }),
                _ => out.stray.push((k + 1, t.to_string())),
            }
        }
        out
    }

    /// The first line named `name`.
    pub(crate) fn get(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }
}

/// `rest` without its comment: up to the first `#`, trimmed. For every value but text.
pub(crate) fn plain(rest: &str) -> &str {
    rest.split('#').next().unwrap_or("").trim()
}

/// A number as short text: as an `f32` when it is exact as one; else with the fewest decimals (9 at most) that
/// are within a billionth of it (421.40000000000003 is `421.4`); else whole. A line left as exported is compared
/// as text and is no edit, so the short text never changes a value by itself.
pub(crate) fn number(x: f64) -> String {
    let f = x as f32;
    if f64::from(f) == x && f.is_finite() {
        return format!("{f}");
    }
    if x.is_finite() && x != 0.0 {
        for d in 0..=9 {
            let s = format!("{x:.d$}");
            if s.parse::<f64>().is_ok_and(|y| (y - x).abs() <= x.abs() * 1e-9) {
                return s;
            }
        }
    }
    format!("{x}")
}

/// Text for a line: `\` and line breaks escaped, and a space or tab at either end written `\s` or `\t`, so a
/// reader that trims the line still gets the text exactly.
pub(crate) fn escape(s: &str) -> String {
    let body = s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r");
    let mark = |c: char| if c == '\t' { "\\t" } else { "\\s" };
    let inner = body.trim_matches([' ', '\t']);
    if inner.len() == body.len() {
        return body;
    }
    let start = body.len() - body.trim_start_matches([' ', '\t']).len();
    if inner.is_empty() {
        return body.chars().map(mark).collect();
    }
    let lead: String = body[..start].chars().map(mark).collect();
    let tail: String = body[start + inner.len()..].chars().map(mark).collect();
    format!("{lead}{inner}{tail}")
}

/// [`escape`]'s inverse; a `\` before any other letter stays as it is.
pub(crate) fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('s') => out.push(' '),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// A value as a line's text.
pub(crate) fn show(v: &Value) -> String {
    match v {
        Value::Number(x) => number(*x),
        Value::Int(i) => i.to_string(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
        Value::Text(t) => escape(t),
        Value::List(items) => items
            .iter()
            .map(|i| match i {
                Value::List(inner) => inner.iter().map(show).collect::<Vec<_>>().join(":"),
                o => show(o),
            })
            .collect::<Vec<_>>()
            .join(" "),
        Value::Curve(points) => points
            .iter()
            .map(|p| format!("{}:{}", number(p[0]), number(p[1])))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn one_number(t: &str) -> Result<f64, String> {
    // Rust reads "nan", "inf" and "infinity" as numbers; a spec has no use for them.
    match t.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(x),
        _ => Err(format!("'{t}' is not a number")),
    }
}

/// The value a line's text holds, for a field of kind `leaf`. The error is a sentence part for a player
/// (`'12oo' is not a number`).
pub(crate) fn read(leaf: Leaf, rest: &str) -> Result<Value, String> {
    match leaf {
        Leaf::Text => Ok(Value::Text(unescape(rest.trim()))),
        Leaf::Number => one_number(plain(rest)).map(Value::Number),
        Leaf::Int => {
            let t = plain(rest);
            t.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| format!("'{t}' is not a whole number"))
        }
        Leaf::Bool => match plain(rest) {
            "yes" => Ok(Value::Bool(true)),
            "no" => Ok(Value::Bool(false)),
            t => Err(format!("'{t}' is not yes or no")),
        },
        Leaf::Enum(names) => {
            let t = plain(rest);
            if names.contains(&t) {
                Ok(Value::Text(t.to_string()))
            } else {
                Err(format!("'{t}' is not one of {}", names.join(" ")))
            }
        }
        Leaf::List => {
            let mut items = Vec::new();
            for tok in plain(rest).split_whitespace() {
                if items.len() >= 4096 {
                    return Err("the list has more than 4096 items".to_string());
                }
                if tok.contains(':') {
                    let inner: Result<Vec<Value>, String> =
                        tok.split(':').map(|t| one_number(t).map(Value::Number)).collect();
                    items.push(Value::List(inner?));
                } else {
                    items.push(Value::Number(one_number(tok)?));
                }
            }
            Ok(Value::List(items))
        }
    }
}

/// `v` with every number the nearest `f32`, widened.
fn narrowed(v: &Value) -> Value {
    match v {
        Value::Number(x) => Value::Number(f64::from(*x as f32)),
        Value::List(items) => Value::List(items.iter().map(narrowed).collect()),
        o => o.clone(),
    }
}

/// Sets `v` at `path` of `x`. A number an `f32` field refuses because it is not exact as one (`0.1`) is set as the
/// nearest `f32`; when that fails too, the first error is the one returned.
pub fn set<T: Paths>(x: &mut T, path: &str, v: &Value) -> Result<(), String> {
    match x.set(path, v) {
        Ok(()) => Ok(()),
        Err(first) => {
            let n = narrowed(v);
            if n != *v && x.set(path, &n).is_ok() {
                Ok(())
            } else {
                Err(first.0)
            }
        }
    }
}

#[cfg(test)]
mod tests;
