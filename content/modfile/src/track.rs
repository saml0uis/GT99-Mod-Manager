//! A track in a mod folder: `track.txt` (its names and the light the title's own settings give it) and its
//! pictures, and the Edit between a player's folder and a fresh export.
//!
//! ```text
//! gtl-track 1 gt2-laguna
//! name.en-US = Laguna Seca Raceway
//! course.scene.car_light.0.rgb = 20 20 20          # red green blue, 0..255
//! course.scene.sky.above = 45 86 137               # red green blue, 0..255
//! course.scene.reflection = day                    # day dusk night
//! ```
//!
//! Only lines a player may change are in the file; a line cannot be added or taken out, and a list keeps its
//! number of items. The road, its walls, lines and grid, and the drawn shapes are not read from a folder yet: a
//! track mod drives exactly as its base does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use ovol::models::records::car::MeshSet;
use ovol::models::records::course::{Cell, Course};
use ovol::models::records::mesh::Mesh;
use ovol::models::records::paths::{self, Leaf, Paths};
use ovol::models::records::texture::TexSet;
use ovol::models::records::value::Value;

use crate::edit::{self, Pic};
use crate::manifest::short;
use crate::specs::FieldEdit;
use crate::texture::{self, Encode, Notes, TexOp};
use crate::{Faults, names, text};

/// The file's name in a track's folder.
pub(crate) const FILE: &str = "track.txt";
/// The first line's start; the track's ID follows.
pub(crate) const HEAD: &str = "gtl-track 1";

/// An installed track as a mod's base: its head, its textures and its cells.
#[derive(Clone, Copy)]
pub struct TrackBase<'a> {
    /// The course head.
    pub course: &'a Course,
    /// Its textures.
    pub textures: &'a TexSet,
    /// Its cells (their meshes say which part of a picture a paint band shows, where a title uses bands).
    pub cells: &'a [Cell],
}

/// What a player changed on one track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackEdit {
    /// The base track's content ID.
    pub base: String,
    /// Changed lines of `track.txt`.
    pub fields: Vec<FieldEdit>,
    /// Picture changes.
    pub textures: Vec<TexOp>,
}

impl TrackEdit {
    /// Whether nothing was changed.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.textures.is_empty()
    }
}

/// The records a [`TrackEdit`] gives: the head and the textures (the cells, the road and the lines are the base's).
#[derive(Clone, Debug, PartialEq)]
pub struct TrackApplied {
    /// The course head.
    pub course: Course,
    /// Its textures.
    pub textures: TexSet,
    /// What the pictures needed beyond the plain case.
    pub notes: Notes,
}

/// The lines a player may change: (path with `*` for an index, lowest, highest, what the numbers are). Each number
/// of a list line is held to the range. Only lines the game draws from: the fog, the reflection's fog, the lamps
/// (the drawn ones come from the course's glow meshes) and the lamp kinds are read by nothing that draws and are
/// left out.
const LIMITS: &[(&str, f64, f64, &str)] = &[
    ("course.scene.car_light.*.rgb", 0.0, 255.0, "red green blue"),
    ("course.scene.car_light.*.factor_4_12", 0.0, 4096.0, "4096 is 1"),
    ("course.scene.sky.above", 0.0, 255.0, "red green blue"),
    ("course.scene.sky.below", 0.0, 255.0, "red green blue"),
    ("course.exposure", 0.5, 4.0, ""),
    ("course.lighting.car_lights.*.toward", -100.0, 100.0, "x y z"),
    ("course.lighting.car_lights.*.colors", -4.0, 16.0, "red:green:blue:alpha"),
    ("course.lighting.scene_lights.*.toward", -100.0, 100.0, "x y z"),
    ("course.lighting.scene_lights.*.colors", -4.0, 16.0, "red:green:blue:alpha"),
    ("course.lighting.shadow_color", 0.0, 4.0, "red green blue alpha"),
];

/// The lines with named values (a choice, yes or no) a player may change.
const CHOICES: &[&str] = &[
    "course.scene.reflection",
    "course.time",
    "course.lighting.car_lights.*.on",
    "course.lighting.scene_lights.*.on",
];

fn glob(pattern: &str, path: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (pattern.split('.').collect(), path.split('.').collect());
    a.len() == b.len() && a.iter().zip(&b).all(|(p, s)| p == s || (*p == "*" && s.parse::<usize>().is_ok()))
}

/// The range of the numbers of line `path`, and what they are. None: not a number line a player may
/// change.
fn limit(path: &str) -> Option<(f64, f64, &'static str)> {
    LIMITS.iter().find(|l| glob(l.0, path)).map(|l| (l.1, l.2, l.3))
}

fn editable(path: &str) -> bool {
    limit(path).is_some() || CHOICES.iter().any(|c| glob(c, path))
}

fn registry() -> &'static [(String, Leaf)] {
    static R: OnceLock<Vec<(String, Leaf)>> = OnceLock::new();
    R.get_or_init(|| {
        let mut all = paths::registry();
        all.retain(|(p, _)| p.starts_with("course."));
        all
    })
}

fn leaf_of(path: &str) -> Option<Leaf> {
    if path.split('.').any(|p| p.parse::<usize>().is_ok_and(|i| i > 4095)) {
        return None;
    }
    // (a list, or a list of lists as a light's three colors: the registry knows their items)
    let list = |inner: &str| paths::known(&format!("{path}{inner}"), registry()).map(|_| Leaf::List);
    paths::known(path, registry()).or_else(|| list(".0")).or_else(|| list(".0.0"))
}

/// The lines of a track: (name, the value's text, the comment).
fn lines(course: &Course) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> =
        course.names.iter().map(|(lang, name)| (format!("name.{lang}"), text::escape(name), String::new())).collect();
    let mut leaves = Vec::new();
    course.leaves("course", &mut leaves);
    for (path, v) in leaves {
        if !editable(&path) {
            continue;
        }
        let Some(leaf) = leaf_of(&path) else { continue };
        let comment = match (leaf, limit(&path)) {
            (Leaf::Enum(names), _) => names.join(" "),
            (Leaf::Bool, _) => "yes or no".to_string(),
            (_, Some((lo, hi, ""))) => format!("{}..{}", text::number(lo), text::number(hi)),
            (_, Some((lo, hi, what))) => format!("{what}, {}..{}", text::number(lo), text::number(hi)),
            _ => String::new(),
        };
        out.push((path, text::show(&v), comment));
    }
    out
}

/// `track.txt` of `course`.
pub fn export_text(course: &Course) -> String {
    let mut s = format!("{HEAD} {}\n", course.id);
    for (name, value, comment) in lines(course) {
        let body = format!("{name} = {value}");
        if comment.is_empty() {
            s.push_str(&body);
        } else {
            s.push_str(&format!("{body:<52}  # {comment}"));
        }
        s.push('\n');
    }
    s
}

/// Whether the line `name` of `track.txt` holds text (a `#` in it is part of the value, not a comment).
pub(crate) fn text_line(name: &str) -> bool {
    name.starts_with("name.")
}

fn name_lang(name: &str) -> Option<&str> {
    let lang = name.strip_prefix("name.")?;
    let ok = !lang.is_empty() && lang.len() <= 16 && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then_some(lang)
}

/// Every number of `v`, in order; None when it holds something else.
fn numbers(v: &Value, out: &mut Vec<f64>) -> bool {
    match v {
        Value::Number(x) => out.push(*x),
        Value::Int(i) => out.push(*i as f64),
        Value::List(items) => return items.iter().all(|i| numbers(i, out)),
        _ => return false,
    }
    true
}

/// The shape of a list value: how many items, and how many numbers each of them has.
fn shape(v: &Value) -> Vec<usize> {
    match v {
        Value::List(items) => items.iter().map(|i| if let Value::List(inner) = i { inner.len() } else { 1 }).collect(),
        _ => Vec::new(),
    }
}

/// `new` with whole numbers as the base value `old` has them (a color's 0..255 parts are whole numbers).
fn typed_like(old: &Value, new: Value) -> Result<Value, String> {
    let whole = |x: f64| if x.fract() == 0.0 && x.abs() < 9e15 { Ok(Value::Int(x as i64)) } else { Err(format!("{} is not a whole number", text::number(x))) };
    match (old, new) {
        (Value::Int(_), Value::Number(x)) => whole(x),
        (Value::List(o), Value::List(n)) => {
            let ints = o.iter().all(|i| matches!(i, Value::Int(_))) && !o.is_empty();
            n.into_iter().map(|i| match i {
                Value::Number(x) if ints => whole(x),
                other => Ok(other),
            }).collect::<Result<Vec<_>, _>>().map(Value::List)
        }
        (_, n) => Ok(n),
    }
}

/// The lines of `text` that differ from a fresh export of `course`. Problems go to `faults` under `file`; with an
/// error among them the edits are not to be used.
pub(crate) fn diff_text(course: &Course, text: &str, file: &str, faults: &mut Faults) -> Vec<FieldEdit> {
    let l = text::Lines::parse(text);
    if l.head != format!("{HEAD} {}", course.id) {
        faults.error(file, format!("this is not the track file of {}. Export again to get it back.", course.id));
        return Vec::new();
    }
    for (no, t) in &l.stray {
        faults.error(file, format!("line {no}: '{}' is not 'name = value'.", short(t)));
    }
    let fresh = lines(course);
    let by_name: BTreeMap<&str, &str> = fresh.iter().map(|(n, v, _)| (n.as_str(), v.as_str())).collect();
    let mut seen = BTreeSet::new();
    let mut edits = Vec::new();
    for line in &l.lines {
        let (name, no) = (line.name.as_str(), line.no);
        if !seen.insert(name) {
            faults.error(file, format!("line {no}: {} is set twice. Keep one line.", short(name)));
            continue;
        }
        let Some(old) = by_name.get(name) else {
            let why = if name.starts_with("name.") && name_lang(name).is_some() {
                "a name in a new language cannot be added here"
            } else {
                "no such line"
            };
            faults.error(file, format!("line {no}: {why}: '{}'. Take it out.", short(name)));
            continue;
        };
        if name_lang(name).is_some() {
            let value = text::unescape(line.rest.trim());
            if value.is_empty() || value.len() > 200 || value.chars().any(char::is_control) {
                faults.error(file, format!("line {no}: {name} is empty, over 200 letters or has a letter that cannot be shown."));
            } else if line.rest.trim() != *old {
                edits.push(FieldEdit { path: name.to_string(), value: Value::Text(value) });
            }
            continue;
        }
        let Some(leaf) = leaf_of(name) else { continue };
        if text::plain(&line.rest) == *old {
            continue;
        }
        let was = course.value(name.strip_prefix("course.").unwrap_or(name));
        let read = text::read(leaf, &line.rest).and_then(|v| match &was {
            Some(w) => typed_like(w, v),
            None => Ok(v),
        });
        let v = match read {
            Ok(v) => v,
            Err(e) => {
                faults.error(file, format!("line {no}: {name}: {e}."));
                continue;
            }
        };
        if let Some(w) = &was
            && shape(w) != shape(&v)
        {
            faults.error(file, format!("line {no}: {} keeps its {} numbers, as '{}'.", short(name), shape(w).iter().sum::<usize>(), short(old)));
            continue;
        }
        if let Some((lo, hi, _)) = limit(name) {
            let mut all = Vec::new();
            if !numbers(&v, &mut all) {
                faults.error(file, format!("line {no}: {} takes numbers.", short(name)));
                continue;
            }
            if let Some(x) = all.iter().find(|x| !x.is_finite() || **x < lo || **x > hi) {
                let side = if *x < lo { "under" } else { "over" };
                let end = if *x < lo { lo } else { hi };
                faults.error(file, format!("line {no}: {name}: {} is {side} {}.", text::number(*x), text::number(end)));
                continue;
            }
        }
        edits.push(FieldEdit { path: name.to_string(), value: v });
    }
    for (name, _, _) in &fresh {
        if !seen.contains(name.as_str()) {
            faults.error(file, format!("{name} is missing. A line cannot be removed; put it back."));
        }
    }
    // Every edit must set: tried on a copy, so a line the record refuses is a fault here.
    if !faults.stops() {
        let mut copy = head_of(course);
        for e in &edits {
            if let Err(why) = apply_one(&mut copy, e) {
                let no = l.get(&e.path).map_or(0, |x| x.no);
                faults.error(file, format!("line {no}: {} cannot be set ({why}).", e.path));
            }
        }
    }
    edits
}

/// `course` without its meshes: what a line can set.
fn head_of(course: &Course) -> Course {
    Course {
        id: course.id.clone(),
        names: course.names.clone(),
        length_m: course.length_m,
        cells: Vec::new(),
        materials: Vec::new(),
        shared: Vec::new(),
        resident: Vec::new(),
        lods: Vec::new(),
        scene: course.scene.clone(),
        lighting: course.lighting.clone(),
        exposure: course.exposure,
        time: course.time,
        look: None,
        resident_draw: Vec::new(),
        sky_light: None,
    }
}

fn apply_one(course: &mut Course, e: &FieldEdit) -> Result<(), String> {
    if let Some(lang) = name_lang(&e.path) {
        let Value::Text(t) = &e.value else { return Err("a name is text".to_string()) };
        let at = course.names.iter_mut().find(|n| n.0 == lang).ok_or("no name in this language")?;
        at.1 = t.clone();
        return Ok(());
    }
    if !editable(&e.path) || leaf_of(&e.path).is_none() {
        return Err("not a line of a track".to_string());
    }
    let path = e.path.strip_prefix("course.").ok_or("not a line of a track")?;
    if course.value(path).is_none() {
        return Err("this track has no such line".to_string());
    }
    // (a file from a stranger comes through diff_text; a stored Edit is held to the same ranges here)
    if let Some((lo, hi, _)) = limit(&e.path) {
        let mut all = Vec::new();
        if !numbers(&e.value, &mut all) || all.iter().any(|x| !x.is_finite() || *x < lo || *x > hi) {
            return Err(format!("outside {}..{}", text::number(lo), text::number(hi)));
        }
    }
    text::set(course, path, &e.value)
}

fn meshes<'a>(course: &'a Course, cells: &'a [Cell]) -> impl Iterator<Item = &'a Mesh> {
    let own = cells.iter().flat_map(|c| &c.meshes);
    own.chain(&course.shared).chain(course.resident.iter().flat_map(|g| &g.meshes))
}

/// The track's materials as a mesh set, for the picture rules cars and tracks share. Its meshes go along only when
/// one draws with a paint band (else every texel of a palette group reads the group's own palette, and no mesh is
/// looked at).
fn view(course: &Course, cells: &[Cell]) -> MeshSet {
    let banded = meshes(course, cells).any(|m| m.ranges.iter().any(|r| r.band != 0));
    MeshSet {
        meshes: if banded { meshes(course, cells).cloned().collect() } else { Vec::new() },
        materials: course.materials.clone(),
        parts: Vec::new(),
    }
}

/// The files of a track's folder, as (path inside the folder, bytes), in path order: `track.txt` and
/// `textures/*.png`.
pub fn export_track(base: &TrackBase<'_>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![(FILE.to_string(), export_text(base.course).into_bytes())];
    let set = view(base.course, base.cells);
    for p in edit::pictures_of(&[&set], base.textures) {
        let pic = edit::picture_of(&[&set], base.textures, &p)?;
        out.push((p.file, texture::png(&pic)?));
    }
    out.sort();
    Ok(out)
}

/// The track's pictures and the mesh set they are read with.
pub(crate) fn pictures(base: &TrackBase<'_>) -> (MeshSet, Vec<Pic>) {
    let set = view(base.course, base.cells);
    let all = edit::pictures_of(&[&set], base.textures);
    (set, all)
}

/// What the player's `files` (path inside the track's folder to bytes) change against a fresh export of `base`.
/// A file named in `unchanged` is as Export wrote it and is not read. `at` is the track's folder inside the mod
/// (`tracks/gt2-laguna/`), for the fault lines. With an error in `faults` the Edit is not to be used.
pub fn diff_track(
    base: &TrackBase<'_>,
    files: &BTreeMap<String, Vec<u8>>,
    unchanged: &BTreeSet<String>,
    at: &str,
    encode: Encode<'_>,
    faults: &mut Faults,
) -> TrackEdit {
    let mut edit = TrackEdit { base: base.course.id.clone(), ..TrackEdit::default() };
    let before = faults.errors();
    let file = format!("{at}{FILE}");
    match files.get(FILE) {
        None => faults.error(&file, "the file is missing. Export again to get it back."),
        Some(_) if unchanged.contains(FILE) => {}
        Some(bytes) if bytes.len() as u64 > names::MAX_TEXT => faults.error(&file, format!("the file is over {} MB.", names::MAX_TEXT >> 20)),
        Some(bytes) => match std::str::from_utf8(bytes) {
            Ok(t) => edit.fields = diff_text(base.course, t.strip_prefix('\u{feff}').unwrap_or(t), &file, faults),
            Err(_) => faults.error(&file, "the file is not plain text (UTF-8). Save it as plain text."),
        },
    }
    if faults.errors() > before {
        return edit;
    }
    let (set, all) = pictures(base);
    let stock: BTreeSet<String> = all.iter().map(|p| p.file.clone()).collect();
    let fresh = |p: &Pic| edit::picture_of(&[&set], base.textures, p);
    let mut resized = 0u64;
    edit.textures = edit::diff_pictures((&all, &stock), &fresh, (files, unchanged), (at, "track"), faults, &mut resized);
    if faults.errors() > before {
        return edit;
    }
    // The Edit is tried on the base: what it cannot do is a fault now, and what it costs is a note.
    match apply_track(base, &edit, encode) {
        Err(why) => faults.error(&file, format!("the changes cannot be used ({why}).")),
        Ok(done) => {
            for m in &done.notes.merged {
                faults.warning(
                    &format!("{at}{}", texture::file_name(m.texture, Some(m.group))),
                    format!("the picture has {} colors, the track's format holds {}. The closest {} are used.", m.colors, m.holds, m.holds),
                );
            }
        }
    }
    if resized > edit::BIG_RESIZED {
        faults.warning(at, format!("the resized pictures take {} MB of memory. Smaller ones load faster.", resized >> 20));
    }
    edit
}

/// The records `edit` gives on `base`. An empty Edit gives the base's own records.
pub fn apply_track(base: &TrackBase<'_>, edit: &TrackEdit, encode: Encode<'_>) -> Result<TrackApplied, String> {
    if edit.base != base.course.id {
        return Err(format!("the changes are for {}, not {}", edit.base, base.course.id));
    }
    let mut course = base.course.clone();
    let mut textures = base.textures.clone();
    for e in &edit.fields {
        apply_one(&mut course, e).map_err(|why| format!("{}: {why}", e.path))?;
    }
    let mut notes = Notes::default();
    if !edit.textures.is_empty() {
        let mut set = view(&course, base.cells);
        notes = texture::apply(&mut [&mut set], &mut textures, &edit.textures, encode)?;
        course.materials = set.materials;
    }
    Ok(TrackApplied { course, textures, notes })
}

#[cfg(test)]
pub(crate) mod tests;
