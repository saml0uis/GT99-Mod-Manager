//! The changed-lines file: the lines of a line file whose values are other than in a fresh export, and a fresh
//! export with those changes put back.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::short;
use crate::text::Lines;

/// The first line of a changed-lines file.
pub(super) const HEAD: &str = "gtl-changes 3";
/// The first line of the version before (no `entries` line was written then): still read.
const HEAD_2: &str = "gtl-changes 2";
/// The most new lines a changed-lines file may add (a car's new paints need 64).
pub(super) const MAX_NEW: usize = 20_000;

/// A line's value and what follows it (the gap and the comment): `46      # front brake torque` is `46` and
/// the rest. A text line is all value.
pub(super) fn split(rest: &str, text: bool) -> (&str, &str) {
    let value = if text { rest } else { crate::text::plain(rest) };
    (value, &rest[value.len()..])
}

fn by_name(l: &Lines) -> Result<BTreeMap<&str, &str>, String> {
    let mut m = BTreeMap::new();
    for line in &l.lines {
        if m.insert(line.name.as_str(), line.rest.as_str()).is_some() {
            return Err(format!("{} is set twice", short(&line.name)));
        }
    }
    Ok(m)
}

/// Which lines of a line file are what: `text(name)` for a line whose value is text (a `#` in it is no comment),
/// `optional(name)` for a line the player may leave out (a new paint's: it keeps what it copied).
#[derive(Clone, Copy)]
pub(crate) struct Kind<'a> {
    /// Whether a line holds text.
    pub text: &'a dyn Fn(&str) -> bool,
    /// Whether a line may be left out.
    pub optional: &'a dyn Fn(&str) -> bool,
}

/// The lines of `player` that are other than in `fresh` (two line files of one kind), as a changed-lines file.
/// Empty when none is. Only the player's own values go in: of a list the items that changed (an item the list
/// already had is named by its place), and no comment.
pub(crate) fn changes(fresh: &str, player: &str, kind: Kind<'_>) -> Result<String, String> {
    let (f, p) = (Lines::parse(fresh), Lines::parse(player));
    let (fm, pm) = (by_name(&f)?, by_name(&p)?);
    let mut out = String::new();
    for line in &f.lines {
        let name = &line.name;
        let Some(now) = pm.get(name.as_str()) else {
            if !(kind.optional)(name) {
                out.push_str(&format!("drop {name}\n"));
            }
            continue;
        };
        let text = (kind.text)(name);
        let (was, value) = (split(&line.rest, text).0, split(now, text).0);
        let (ft, pt): (Vec<&str>, Vec<&str>) = match text {
            true => (was.split(' ').collect(), value.split(' ').collect()),
            false => (was.split_whitespace().collect(), value.split_whitespace().collect()),
        };
        if ft == pt {
            continue;
        }
        // An item is written as it is, as `=` when the list has it at this place, or as `=k` when the list has it
        // at place k: nothing the list already held is spelled out.
        let plain_items = pt.iter().all(|t| !t.is_empty() && !t.starts_with('='));
        let as_items = match text {
            true => ft.len() == pt.len() && ft.len() >= 2 && plain_items && ft.iter().all(|t| !t.is_empty()),
            false => plain_items && !(ft.len() <= 1 && pt.len() == 1),
        };
        if !as_items {
            out.push_str(&format!("val {name} = {value}\n"));
            continue;
        }
        let place: BTreeMap<&str, usize> = if text {
            BTreeMap::new()
        } else {
            ft.iter().enumerate().rev().map(|(k, t)| (*t, k)).collect()
        };
        let items: Vec<String> = pt
            .iter()
            .enumerate()
            .map(|(k, t)| match (ft.get(k) == Some(t), place.get(t)) {
                (true, _) => "=".to_string(),
                (false, Some(at)) => format!("={at}"),
                (false, None) => t.to_string(),
            })
            .collect();
        out.push_str(&format!("items {name} = {}\n", items.join(" ")));
    }
    for line in p.lines.iter().filter(|l| !fm.contains_key(l.name.as_str())) {
        out.push_str(&format!("set {} = {}\n", line.name, split(&line.rest, (kind.text)(&line.name)).0));
    }
    Ok(if out.is_empty() { out } else { format!("{HEAD}\n{out}") })
}

enum Op<'a> {
    Drop,
    Set(&'a str),
    Val(&'a str),
    Items(&'a str),
}

/// The lines of a changed-lines file after its first, which must be [`HEAD`] (or the version before).
pub(super) fn change_lines(changes: &str) -> Result<impl Iterator<Item = &str>, String> {
    let mut lines = changes.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    match lines.next() {
        Some(HEAD | HEAD_2) => Ok(lines.filter(|l| !l.is_empty())),
        Some(other) if other.starts_with("gtl-changes ") => Err("it was made by another version of the game".into()),
        _ => Err(format!("it does not start with the line '{HEAD}'")),
    }
}

/// `fresh` with the changed lines of `changes` ([`changes`]) put on it: the player's file again, value for value
/// (the comments are the fresh file's).
pub(crate) fn changed(fresh: &str, changes: &str, text: &dyn Fn(&str) -> bool) -> Result<String, String> {
    let f = Lines::parse(fresh);
    let fm = by_name(&f)?;
    let mut ops: BTreeMap<&str, Op<'_>> = BTreeMap::new();
    let mut new: Vec<(&str, &str)> = Vec::new();
    let mut new_names: BTreeSet<&str> = BTreeSet::new();
    for line in change_lines(changes)? {
        let bad = || format!("'{}' is not a line of this file", short(line));
        let (word, rest) = line.split_once(' ').ok_or_else(bad)?;
        let (name, op) = match word {
            "drop" => (rest, Op::Drop),
            "set" | "val" | "items" => {
                let (name, value) = rest.split_once('=').ok_or_else(bad)?;
                let (name, value) = (name.strip_suffix(' ').ok_or_else(bad)?, value.strip_prefix(' ').unwrap_or(value));
                match word {
                    "set" => (name, Op::Set(value)),
                    "val" => (name, Op::Val(value)),
                    _ => (name, Op::Items(value)),
                }
            }
            _ => return Err(bad()),
        };
        if name.is_empty() || name != name.trim() {
            return Err(bad());
        }
        let known = fm.contains_key(name);
        if !known && !matches!(op, Op::Set(_)) {
            return Err(format!("{} is not a line of this file", short(name)));
        }
        let twice = match known {
            true => ops.insert(name, op).is_some(),
            false => {
                let Op::Set(v) = op else { return Err(bad()) };
                if new.len() >= MAX_NEW {
                    return Err(format!("it adds over {MAX_NEW} lines"));
                }
                new.push((name, v));
                !new_names.insert(name)
            }
        };
        if twice {
            return Err(format!("{} is changed twice", short(name)));
        }
    }
    let mut out = format!("{}\n", f.head);
    for line in &f.lines {
        let name = &line.name;
        let text = text(name);
        let (was, after) = split(&line.rest, text);
        match ops.get(name.as_str()) {
            None => out.push_str(&format!("{name} = {}\n", line.rest)),
            Some(Op::Drop) => {}
            Some(Op::Set(v)) => out.push_str(&format!("{name} = {v}\n")),
            Some(Op::Val(v)) => out.push_str(&format!("{name} = {v}{after}\n")),
            Some(Op::Items(v)) => {
                let ft: Vec<&str> = if text { was.split(' ').collect() } else { was.split_whitespace().collect() };
                let no_item = || format!("{} has {} items in this file", short(name), ft.len());
                let mut all: Vec<&str> = Vec::new();
                for (k, item) in v.split(' ').enumerate() {
                    all.push(match item.strip_prefix('=') {
                        Some("") => ft.get(k).copied().ok_or_else(no_item)?,
                        Some(at) if !text => {
                            at.parse::<usize>().ok().and_then(|at| ft.get(at).copied()).ok_or_else(no_item)?
                        }
                        _ => item,
                    });
                }
                out.push_str(&format!("{name} = {}{after}\n", all.join(" ")));
            }
        }
    }
    for (name, v) in new {
        out.push_str(&format!("{name} = {v}\n"));
    }
    Ok(out)
}
