//! `specs.txt`: a car's name, year, price and specs as plain lines, `path = value  # unit, limits`.
//!
//! * GT1, GT3 and GT4 cars: every field of the record's description, spec and title facts by its path
//!   (`car.spec.body.mass_kg = 1560`), in the record's own units, so the text round trip is exact. A field the
//!   title does not have is a commented line; removing the `#` sets it.
//! * GT2 cars: GT2's physics reads GT2's rows, so the file is the car's own stock rows as GT2 stores them, one
//!   line a field (`engine.rev_limit = 80  # one step is 100 rpm (8000 rpm), 0..255`), after the same name, year
//!   and price lines.
//!
//! Reading compares each line with the line a fresh export writes: an equal line is no change and is never set.
//! Only changed lines become [`FieldEdit`]s (or [`RowEdit`]s). A line the export wrote and the file lacks is an
//! error: no path unsets a field.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ovol::models::records::car::Car;
use ovol::models::records::gt2_rows::CarRows;
use ovol::models::records::gt2_rows_text::{RowField, RowText};
use ovol::models::records::model::Names;
use ovol::models::records::paths::{self, Leaf, Paths};
use ovol::models::records::value::Value;

use crate::manifest::short;
use crate::{Faults, text};

/// The file's name in a car's folder.
pub(crate) const FILE: &str = "specs.txt";
/// The first line's start; the car's ID follows, then `rows` for a GT2 car.
pub(crate) const HEAD: &str = "gtl-specs 1";

/// One changed line: the path (or `name.<language>`, `short_name.<language>`, `grade.<language>`) and its new value.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldEdit {
    /// The line's name.
    pub path: String,
    /// The new value.
    pub value: Value,
}

/// One changed line of a GT2 car's rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowEdit {
    /// The slot (`engine`, `gear`, `tire_size_front`).
    pub slot: String,
    /// The field, by the layout's name.
    pub field: String,
    /// The new value, as GT2 stores it.
    pub value: i64,
}

/// A number's allowed range and unit, by path (`*` stands for one part). The game's own: the widest values the
/// presenter maps into GT2's rows without clamping.
const LIMITS: &[(&str, f64, f64, &str)] = &[
    ("car.description.year", 1886.0, 2100.0, ""),
    ("car.description.price", 0.0, 16_777_215.0, "credits"),
    ("car.spec.body.mass_kg", 300.0, 5000.0, "kg"),
    ("car.spec.body.front_weight", 0.2, 0.8, "share on the front axle"),
    ("car.spec.body.length_m", 0.0, 6.5, "m"),
    ("car.spec.body.width_m", 0.0, 6.5, "m"),
    ("car.spec.body.height_m", 0.0, 6.5, "m"),
    ("car.spec.body.wheelbase_m", 1.0, 6.5, "m"),
    ("car.spec.body.track_m.*", 0.5, 6.5, "m"),
    ("car.spec.body.ride_height_m.*", 0.02, 0.4, "m"),
    ("car.spec.body.cg_height_m", 0.0, 2.0, "m"),
    ("car.spec.body.chassis_grip.*", 0.0, 2.55, ""),
    ("car.spec.engine.idle_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.redline_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.rev_limit_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.shift_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.drag_nm", 0.0, 6400.0, "N.m"),
    ("car.spec.engine.rated.power_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.rated.torque_rpm", 500.0, 25_500.0, "rpm"),
    ("car.spec.engine.rated.torque_nm", 0.0, 6400.0, "N.m"),
    ("car.spec.engine.rated.power_w", 0.0, 3_000_000.0, "W"),
    ("car.spec.engine.rated.displacement_cc", 0.0, 30_000.0, "cc"),
    ("car.spec.gearbox.reverse", 0.2, 8.0, ""),
    ("car.spec.gearbox.final_drive", 1.0, 8.0, ""),
    ("car.spec.drivetrain.center_split", 0.0, 1.0, "share"),
    ("car.spec.brakes.torque_nm.*", 0.0, 20_000.0, "N.m"),
    ("car.spec.steering.max_angle_rad", 0.1, 1.2, "rad"),
    ("car.spec.axles.*.bound.low_force_n", 0.0, 12_495.0, "N"),
    ("car.spec.axles.*.bound.high_force_n", 0.0, 12_495.0, "N"),
    ("car.spec.axles.*.rebound.low_force_n", 0.0, 12_495.0, "N"),
    ("car.spec.axles.*.rebound.high_force_n", 0.0, 12_495.0, "N"),
    ("car.spec.axles.*.camber_rad", -0.2, 0.2, "rad"),
    ("car.spec.axles.*.toe_rad", -0.05, 0.05, "rad"),
    ("car.spec.tires.*.size.width_m", 0.1, 0.5, "m"),
    ("car.spec.tires.*.size.aspect", 0.2, 1.0, "height / width"),
    ("car.spec.tires.*.size.rim_m", 0.2, 0.7, "m"),
    ("car.spec.tires.*.compound.grip", 0.0, 2.55, ""),
];

/// The lists with rules of their own: (path, fewest items, most items, numbers an item, range of each number of an
/// item, what a player reads).
type ListRule = (&'static str, usize, usize, usize, &'static [(f64, f64)], &'static str);
const LISTS: &[ListRule] = &[
    (
        "car.spec.engine.torque_curve",
        2,
        32,
        2,
        &[(0.0, 25_500.0), (0.0, TORQUE_NM)],
        "rpm:N.m, 2 to 16 points, rpm rising, at most 1311 N.m",
    ),
    ("car.spec.gearbox.ratios", 1, 8, 1, &[(0.2, 8.0)], "1 to 7 gears, each 0.2..8"),
];

/// The most torque a curve point holds: past it GT2's conversion of the point wraps to a negative torque
/// (`kgf_to_q4`; 13374 of a GT2 row's steps of 0.098 N.m).
const TORQUE_NM: f64 = 1311.0;
/// The same in a GT2 row's steps.
const TORQUE_STEPS: i64 = 13_374;

/// How many items of a list the physics uses (16 curve points, 7 forward gears): more are accepted, as some base
/// cars have them, and said to be dropped.
const USED: &[(&str, usize, &str)] =
    &[("car.spec.engine.torque_curve", 16, "points"), ("car.spec.gearbox.ratios", 7, "gears")];

/// What a changed list loses in a race, or None.
fn list_note(path: &str, v: &Value) -> Option<String> {
    let (_, most, what) = USED.iter().find(|u| u.0 == path)?;
    let Value::List(items) = v else { return None };
    (items.len() > *most).then(|| format!("only the first {most} {what} are used in a race; this line has {}.", items.len()))
}

/// A GT2 row's gear ratio, in its steps of 0.001: 0.2 to 8, as in the other games.
const ROW_RATIO: (i64, i64) = (200, 8000);

/// The range a changed line of a GT2 row must be in where the range of its type holds values no race can load:
/// a gearbox of 1 to 7 gears (the race has 8 slots, reverse first), 1 to 16 curve points, a torque point GT2's
/// conversion does not wrap, and for the numbers the race reads as signed 16-bit ones (ratios, final drives,
/// mass, wheelbase, height, the front weight share) the ranges the other games' cars have, in the row's units:
/// past them the number turns negative in the race.
fn row_limit(name: &str) -> Option<(i64, i64)> {
    let (slot, field) = name.split_once('.')?;
    match (slot, field) {
        ("gear", "n_gears") => Some((1, 7)),
        ("gear", f) if f.starts_with("ratio") => Some(ROW_RATIO),
        ("gear", f) if f.starts_with("final_") => Some((1000, 8000)),
        ("engine", "n_points") => Some((1, 16)),
        ("engine", f) if f.strip_prefix("torque").is_some_and(|n| n.parse::<u8>().is_ok()) => Some((0, TORQUE_STEPS)),
        ("chassis", "mass") => Some((300, 5000)),
        ("chassis", "wheelbase") => Some((1000, 6500)),
        ("chassis", "height") => Some((0, 6500)),
        ("chassis", "front_weight") => Some((20, 80)),
        _ => None,
    }
}

/// A row field's range for a player: its type's, inside [`row_limit`].
fn row_range(name: &str, f: &RowField) -> (i64, i64) {
    match row_limit(name) {
        Some((lo, hi)) => (lo.max(f.min), hi.min(f.max)),
        None => (f.min, f.max),
    }
}

/// A unit read from a field's own name (`mass_kg`: kg), for fields with no line in [`LIMITS`].
const UNITS: &[(&str, &str)] = &[
    ("_kgm2", "kg.m^2"),
    ("_radps", "rad/s"),
    ("_kmh", "km/h"),
    ("_npm", "N/m"),
    ("_mps", "m/s"),
    ("_rpm", "rpm"),
    ("_rad", "rad"),
    ("_nm", "N.m"),
    ("_kg", "kg"),
    ("_cc", "cc"),
    ("_m2", "m^2"),
    ("_ps", "1/s"),
    ("_w", "W"),
    ("_n", "N"),
    ("_m", "m"),
];

fn glob(pattern: &str, path: &str) -> bool {
    let (mut a, mut b) = (pattern.split('.'), path.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x == "*" || x == y => {}
            _ => return false,
        }
    }
}

fn limit(path: &str) -> Option<(f64, f64, &'static str)> {
    LIMITS.iter().find(|l| glob(l.0, path)).map(|l| (l.1, l.2, l.3))
}

fn unit_of(path: &str) -> &'static str {
    // The field's own name: the last part that is not an index.
    let field = path.rsplit('.').find(|p| p.parse::<usize>().is_err()).unwrap_or("");
    UNITS.iter().find(|u| field.ends_with(u.0)).map(|u| u.1).unwrap_or("")
}

fn registry() -> &'static [(String, Leaf)] {
    static R: OnceLock<Vec<(String, Leaf)>> = OnceLock::new();
    R.get_or_init(|| {
        let mut all = paths::registry();
        all.retain(|(p, _)| p.starts_with("car."));
        all
    })
}

/// What kind of value the line `path` holds; None: no such field.
fn leaf_of(path: &str) -> Option<Leaf> {
    // An index over 63 is no field of a car (and the setter would grow a list up to it).
    if path.split('.').any(|p| p.parse::<usize>().is_ok_and(|i| i > 63)) {
        return None;
    }
    // A fixed list of plain values (eight grip numbers) is one line, though its items are the known paths.
    paths::known(path, registry()).or_else(|| paths::known(&format!("{path}.0"), registry()).map(|_| Leaf::List))
}

/// The three name lists of a description: the line prefix and the list.
const NAME_LISTS: [&str; 3] = ["name", "short_name", "grade"];

fn name_list<'a>(car: &'a Car, which: &str) -> Option<&'a Names> {
    match which {
        "name" => Some(&car.description.names),
        "short_name" => car.description.short_names.as_ref(),
        _ => car.description.grade.as_ref(),
    }
}

/// Whether a description or spec path is written by its own rule and not as a path line.
fn own_rule(path: &str) -> bool {
    ["car.description.names", "car.description.short_names", "car.description.grade", "car.description.label"]
        .iter()
        .any(|p| path == *p || path.strip_prefix(p).is_some_and(|r| r.starts_with('.')))
}

/// One line of the file: its name, its value's text (None: a commented line for a field with no value) and its
/// comment.
struct Out {
    name: String,
    value: Option<String>,
    comment: String,
}

fn comment_for(path: &str, leaf: Leaf) -> String {
    if let Some(l) = LISTS.iter().find(|l| l.0 == path) {
        return l.5.to_string();
    }
    match leaf {
        Leaf::Enum(names) => names.join(" "),
        Leaf::Bool => "yes or no".to_string(),
        Leaf::Text => String::new(),
        _ => match limit(path) {
            Some((lo, hi, "")) => format!("{}..{}", text::number(lo), text::number(hi)),
            Some((lo, hi, unit)) => format!("{unit}, {}..{}", text::number(lo), text::number(hi)),
            None => unit_of(path).to_string(),
        },
    }
}

/// The name, description, spec and facts lines of a car, set ones first in the record's order, then the unset.
fn record_lines(car: &Car, spec: bool) -> Vec<Out> {
    let mut out = Vec::new();
    for which in NAME_LISTS {
        for (lang, name) in name_list(car, which).map(Vec::as_slice).unwrap_or(&[]) {
            out.push(Out {
                name: format!("{which}.{lang}"),
                value: Some(text::escape(name)),
                comment: String::new(),
            });
        }
    }
    let mut leaves = Vec::new();
    car.description.leaves("car.description", &mut leaves);
    if spec {
        car.spec.leaves("car.spec", &mut leaves);
        car.facts.leaves("car.facts", &mut leaves);
    }
    let mut set = std::collections::BTreeSet::new();
    for (path, v) in leaves {
        if own_rule(&path) {
            continue;
        }
        let Some(leaf) = leaf_of(&path) else { continue };
        set.insert(path.clone());
        out.push(Out {
            comment: comment_for(&path, leaf),
            name: path,
            value: Some(text::show(&v)),
        });
    }
    // Fields with no value: a commented line each, for the paths that name one field (no list item).
    let all = registry();
    for (path, leaf) in all {
        let wanted = path.starts_with("car.description.")
            || (spec && (path.starts_with("car.spec.") || path.starts_with("car.facts.")));
        if !wanted || path.contains('*') || own_rule(path) || set.contains(path) {
            continue;
        }
        if *leaf == Leaf::List {
            // A list of whole values is one line; a list of records has a line for each item's fields.
            let items = format!("{path}.*");
            let whole = all
                .iter()
                .filter(|(p, _)| p.starts_with(&items))
                .all(|(p, _)| p[items.len()..].split('.').all(|s| s.is_empty() || s == "*" || s.parse::<usize>().is_ok()));
            if !whole {
                continue;
            }
        }
        // A part of a fixed list that is set as a whole (a size-8 list of numbers) is not a line of its own.
        if set.iter().any(|s| path.strip_prefix(s.as_str()).is_some_and(|r| r.starts_with('.'))) {
            continue;
        }
        out.push(Out {
            name: path.clone(),
            value: None,
            comment: match comment_for(path, *leaf) {
                c if c.is_empty() => "not set by this game".to_string(),
                c => format!("{c}; not set by this game"),
            },
        });
    }
    out
}

fn print(head: String, lines: &[Out]) -> String {
    let mut s = head;
    s.push('\n');
    for l in lines {
        let body = match &l.value {
            Some(v) => format!("{} = {v}", l.name),
            None => format!("# {} =", l.name),
        };
        if l.comment.is_empty() {
            s.push_str(&body);
        } else {
            s.push_str(&format!("{body:<44}  # {}", l.comment));
        }
        s.push('\n');
    }
    s
}

/// `specs.txt` of a GT1, GT3 or GT4 car.
pub fn export(car: &Car) -> String {
    print(format!("{HEAD} {}", car.id), &record_lines(car, true))
}

/// Whether `rest` (a line's text after `=`) holds the same value as the exported `value` for a field of `leaf`:
/// text is compared whole, any other value without its comment.
fn same(leaf: Option<Leaf>, rest: &str, value: &str) -> bool {
    match leaf {
        Some(Leaf::Text) | None => rest.trim() == value,
        _ => text::plain(rest) == value,
    }
}

fn range_fault(name: &str, shown: &str, x: f64, lo: f64, hi: f64, unit: &str) -> Option<String> {
    let unit = if unit.is_empty() { String::new() } else { format!(" ({unit})") };
    if x < lo {
        Some(format!("{name} = {shown} is under {}{unit}.", text::number(lo)))
    } else if x > hi {
        Some(format!("{name} = {shown} is over {}{unit}.", text::number(hi)))
    } else {
        None
    }
}

/// Why the changed value `v` of `path` is refused, or None.
fn value_fault(path: &str, v: &Value, shown: &str) -> Option<String> {
    if let Some(rule) = LISTS.iter().find(|l| l.0 == path) {
        let Value::List(items) = v else { return None };
        let bad = || format!("{} needs {}.", path.rsplit('.').next().unwrap_or(path).replace('_', " "), rule.5);
        if items.len() < rule.1 || items.len() > rule.2 {
            return Some(bad());
        }
        let mut last = f64::NEG_INFINITY;
        for item in items {
            let nums: Vec<f64> = match item {
                Value::Number(x) => vec![*x],
                Value::List(inner) => inner
                    .iter()
                    .filter_map(|x| if let Value::Number(x) = x { Some(*x) } else { None })
                    .collect(),
                _ => Vec::new(),
            };
            if nums.len() != rule.3 || nums.iter().zip(rule.4).any(|(x, r)| *x < r.0 || *x > r.1) {
                return Some(bad());
            }
            // The first number of a point rises (a curve's rpm).
            if rule.3 > 1 {
                // (some GT2 cars' own curves end in their last point repeated: a changed line may not)
                if nums[0] == last {
                    let name = path.rsplit('.').next().unwrap_or(path).replace('_', " ");
                    return Some(format!("{name}: two points have {} rpm. Take the repeated point out.", text::number(last)));
                }
                if nums[0] < last {
                    return Some(bad());
                }
                last = nums[0];
            }
        }
        return None;
    }
    let (lo, hi, unit) = limit(path)?;
    match v {
        Value::Number(x) => range_fault(path, shown, *x, lo, hi, unit),
        Value::Int(i) => range_fault(path, shown, *i as f64, lo, hi, unit),
        _ => None,
    }
}

/// A line's name as a names line: (which list, the language).
fn name_line(name: &str) -> Option<(&'static str, &str)> {
    let (which, lang) = name.split_once('.')?;
    let which = NAME_LISTS.into_iter().find(|w| *w == which)?;
    let ok = !lang.is_empty() && lang.len() <= 16 && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then_some((which, lang))
}

/// The changed name, description, spec and facts lines of `l` against the fresh `export` lines. `taken` gets the
/// name of every line this rule read.
fn record_diff(
    l: &text::Lines,
    fresh: &[Out],
    file: &str,
    faults: &mut Faults,
    taken: &mut std::collections::BTreeSet<String>,
    spec: bool,
) -> Vec<FieldEdit> {
    let by_name: BTreeMap<&str, &Out> = fresh.iter().map(|o| (o.name.as_str(), o)).collect();
    let mut edits = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for line in &l.lines {
        let name = line.name.as_str();
        let is_path = name.starts_with("car.");
        if !is_path && name_line(name).is_none() && !NAME_LISTS.iter().any(|w| name.starts_with(&format!("{w}."))) {
            continue;
        }
        taken.insert(name.to_string());
        if !seen.insert(name) {
            faults.error(file, format!("line {}: {} is set twice. Keep one line.", line.no, short(name)));
            continue;
        }
        if !is_path {
            match name_line(name) {
                Some(_) => {
                    let value = text::unescape(line.rest.trim());
                    if value.len() > 200 || value.chars().any(|c| c.is_control() && c != '\n') {
                        faults.error(file, format!("line {}: {name} is over 200 letters or has a letter that cannot be shown.", line.no));
                    } else if by_name.get(name).and_then(|o| o.value.as_deref()) != Some(line.rest.trim()) {
                        edits.push(FieldEdit {
                            path: name.to_string(),
                            value: Value::Text(value),
                        });
                    }
                }
                None => faults.error(
                    file,
                    format!("line {}: '{}' is not a language. Write it like name.en-US.", line.no, short(name)),
                ),
            }
            continue;
        }
        // (one item of a list with rules would get past them: the list is one line)
        if let Some(list) = LISTS.iter().find(|l| name.strip_prefix(l.0).is_some_and(|r| r.starts_with('.'))) {
            faults.error(file, format!("line {}: write the whole list on the line {}.", line.no, list.0));
            continue;
        }
        let allowed = name.starts_with("car.description.")
            || (spec && (name.starts_with("car.spec.") || name.starts_with("car.facts.")));
        let leaf = if allowed && !own_rule(name) { leaf_of(name) } else { None };
        let Some(leaf) = leaf else {
            faults.error(file, format!("line {}: no such field '{}'.", line.no, short(name)));
            continue;
        };
        if let Some(Some(old)) = by_name.get(name).map(|o| o.value.as_deref())
            && same(Some(leaf), &line.rest, old)
        {
            continue;
        }
        let shown = if leaf == Leaf::Text { line.rest.trim() } else { text::plain(&line.rest) };
        match text::read(leaf, &line.rest) {
            Err(e) => faults.error(file, format!("line {}: {name}: {e}.", line.no)),
            Ok(v) => match value_fault(name, &v, &short(shown)) {
                Some(why) => faults.error(file, format!("line {}: {why}", line.no)),
                None => {
                    if let Some(note) = list_note(name, &v) {
                        faults.warning(file, format!("line {}: {note}", line.no));
                    }
                    edits.push(FieldEdit {
                        path: name.to_string(),
                        value: v,
                    })
                }
            },
        }
    }
    for o in fresh {
        if o.value.is_some() && !seen.contains(o.name.as_str()) {
            faults.error(
                file,
                format!("{} is missing. A value cannot be removed; put the line back.", o.name),
            );
        }
    }
    edits
}

fn head_ok(l: &text::Lines, id: &str, rows: bool, file: &str, faults: &mut Faults) -> bool {
    let want = if rows { format!("{HEAD} {id} rows") } else { format!("{HEAD} {id}") };
    if l.head == want {
        return true;
    }
    faults.error(
        file,
        format!("this is not the specs file of {id}. Export again to get it back."),
    );
    false
}

fn strays(l: &text::Lines, taken: &std::collections::BTreeSet<String>, file: &str, faults: &mut Faults) {
    for (no, t) in &l.stray {
        faults.error(file, format!("line {no}: '{}' is not 'field = value'.", short(t)));
    }
    for line in &l.lines {
        if !taken.contains(&line.name) {
            faults.error(file, format!("line {}: no such field '{}'.", line.no, short(&line.name)));
        }
    }
}

/// The lines of `text` that differ from a fresh export of `car` (a GT1, GT3 or GT4 car). Problems go to `faults`
/// under `file`; with an error among them the edits are not to be used.
pub fn diff(car: &Car, text: &str, file: &str, faults: &mut Faults) -> Vec<FieldEdit> {
    let l = text::Lines::parse(text);
    if !head_ok(&l, &car.id, false, file, faults) {
        return Vec::new();
    }
    let before = faults.0.len();
    let mut taken = Default::default();
    let edits = record_diff(&l, &record_lines(car, true), file, faults, &mut taken, true);
    strays(&l, &taken, file, faults);
    // Every edit must set: tried on a copy, so a line the record refuses is a fault with its line number here.
    if faults.0.len() == before {
        let mut copy = car.clone();
        for e in &edits {
            if let Err(why) = apply_one(&mut copy, e) {
                let no = l.get(&e.path).map(|x| x.no).unwrap_or(0);
                faults.error(file, format!("line {no}: {} cannot be set ({why}).", e.path));
            }
        }
        // Gears a race does not use: an adjustable box takes its ratios from the top speed setting.
        let g = &copy.spec.gearbox;
        if g.adjustable == Some(true) && g.top_speed_kmh.is_some_and(|t| t[2] != 0.0) {
            for e in edits.iter().filter(|e| GEARS_SET.contains(&e.path.as_str())) {
                let no = l.get(&e.path).map(|x| x.no).unwrap_or(0);
                faults.warning(file, format!("line {no}: {}: {GEARS_FROM_LEVEL} Set car.spec.gearbox.adjustable to no to use your own.", e.path));
            }
        }
    }
    edits
}

/// The lines of a GT1, GT3 or GT4 car that an adjustable gearbox sets by itself in a race.
const GEARS_SET: [&str; 2] = ["car.spec.gearbox.ratios", "car.spec.gearbox.final_drive"];
/// What Check says of a changed gear line on such a car.
const GEARS_FROM_LEVEL: &str = "the gears are set from the top speed setting in a race.";

fn apply_one(car: &mut Car, e: &FieldEdit) -> Result<(), String> {
    if let Some((which, lang)) = name_line(&e.path) {
        let Value::Text(t) = &e.value else {
            return Err("a name is text".to_string());
        };
        let list = match which {
            "name" => &mut car.description.names,
            "short_name" => car.description.short_names.get_or_insert_default(),
            _ => car.description.grade.get_or_insert_default(),
        };
        match list.iter_mut().find(|n| n.0 == lang) {
            Some(n) => n.1 = t.clone(),
            None => list.push((lang.to_string(), t.clone())),
        }
        return Ok(());
    }
    let path = e.path.strip_prefix("car.").ok_or_else(|| "not a field of a car".to_string())?;
    if own_rule(&e.path) || leaf_of(&e.path).is_none() {
        return Err("not a field of a car".to_string());
    }
    text::set(car, path, &e.value)
}

/// Sets the changed lines on `car`.
pub fn apply(car: &mut Car, edits: &[FieldEdit]) -> Result<(), String> {
    for e in edits {
        apply_one(car, e).map_err(|why| format!("{}: {why}", e.path))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// GT2 cars: their own rows

/// Fields of a row that are table plumbing, not the car's specs: the owner key, string numbers, the sound set,
/// links to other tables, a part's price and stage, and bytes GT2 never reads.
fn plumbing(slot: &str, name: &str) -> bool {
    matches!(name, "owner" | "price" | "stage" | "sound_set")
        || name.starts_with("str_")
        || name.starts_with("unread")
        || (slot.starts_with("tires_") && matches!(name, "size" | "compound" | "force_vol"))
}

/// A slot of a GT2 car's stock set-up: its name in the file and its row.
pub(crate) type Slot<'a> = (&'static str, &'a dyn RowText);

macro_rules! car_slots {
    ($($slot:ident / $part:ident),*) => {
        /// The stock rows of car row `car` of `db`, one for each slot a player can edit, with the two tire sizes.
        pub fn gt2_slots(db: &CarRows, car: usize) -> Result<Vec<Slot<'_>>, String> {
            let c = db.cars.get(car).ok_or_else(|| format!("no car row {car}"))?;
            let mut out: Vec<Slot<'_>> = Vec::new();
            $(
                let row = db.$slot.get(usize::from(c.$part))
                    .ok_or_else(|| format!("the {} table has no row {}", stringify!($slot), c.$part))?;
                out.push((stringify!($slot), row));
            )*
            let front = db.tires_front.get(usize::from(c.part_tires_front)).ok_or("no front tires row")?;
            let rear = db.tires_rear.get(usize::from(c.part_tires_rear)).ok_or("no rear tires row")?;
            out.push(("tire_size_front", db.tire_size.get(usize::from(front.size)).ok_or("no front tire size row")?));
            out.push(("tire_size_rear", db.tire_size.get(usize::from(rear.size)).ok_or("no rear tire size row")?));
            Ok(out)
        }

        /// Writes the changed fields into `db` for car row `car`. A row another car also points at is never
        /// changed in place: a copy is added at the end of its table and this car pointed at it, so two cars of
        /// one mod cannot change each other.
        pub fn gt2_apply(db: &mut CarRows, car: usize, edits: &[RowEdit]) -> Result<(), String> {
            if car >= db.cars.len() {
                return Err(format!("no car row {car}"));
            }
            for e in edits {
                if plumbing(&e.slot, &e.field) {
                    return Err(format!("{}.{} is not a field a mod sets", e.slot, e.field));
                }
                match e.slot.as_str() {
                    $(
                        stringify!($slot) => {
                            let mut at = usize::from(db.cars[car].$part);
                            if at >= db.$slot.len() {
                                return Err(format!("the {} table has no row {at}", e.slot));
                            }
                            if db.cars.iter().filter(|c| usize::from(c.$part) == at).count() > 1 {
                                let copy = db.$slot[at];
                                db.$slot.push(copy);
                                at = db.$slot.len() - 1;
                                db.cars[car].$part = u16::try_from(at).map_err(|_| format!("the {} table is full", e.slot))?;
                            }
                            db.$slot[at].set(&e.field, e.value).map_err(|x| x.0)?;
                        }
                    )*
                    "tire_size_front" | "tire_size_rear" => tire_size(db, car, e)?,
                    o => return Err(format!("a car has no rows named {o}")),
                }
            }
            Ok(())
        }
    };
}

car_slots!(
    brake / part_brake,
    brake_controller / part_brake_controller,
    steer / part_steer,
    chassis / part_chassis,
    engine / part_engine,
    drivetrain / part_drivetrain,
    gear / part_gear,
    suspension / part_suspension,
    lsd / part_lsd
);

/// A tire size edit: the car's own tires row first (a copy when another car shares it), then a size row of its
/// own (a copy when any other tires row, front or rear, names the same one).
fn tire_size(db: &mut CarRows, car: usize, e: &RowEdit) -> Result<(), String> {
    let full = |_| "a tire table is full".to_string();
    let front = e.slot == "tire_size_front";
    let size = if front {
        let mut at = usize::from(db.cars[car].part_tires_front);
        if at >= db.tires_front.len() {
            return Err(format!("no front tires row {at}"));
        }
        if db.cars.iter().filter(|c| usize::from(c.part_tires_front) == at).count() > 1 {
            let copy = db.tires_front[at];
            db.tires_front.push(copy);
            at = db.tires_front.len() - 1;
            db.cars[car].part_tires_front = u16::try_from(at).map_err(full)?;
        }
        (at, usize::from(db.tires_front[at].size))
    } else {
        let mut at = usize::from(db.cars[car].part_tires_rear);
        if at >= db.tires_rear.len() {
            return Err(format!("no rear tires row {at}"));
        }
        if db.cars.iter().filter(|c| usize::from(c.part_tires_rear) == at).count() > 1 {
            let copy = db.tires_rear[at];
            db.tires_rear.push(copy);
            at = db.tires_rear.len() - 1;
            db.cars[car].part_tires_rear = u16::try_from(at).map_err(full)?;
        }
        (at, usize::from(db.tires_rear[at].size))
    };
    let (tires, mut at) = size;
    if at >= db.tire_size.len() {
        return Err(format!("no tire size row {at}"));
    }
    let users = db.tires_front.iter().filter(|t| usize::from(t.size) == at).count()
        + db.tires_rear.iter().filter(|t| usize::from(t.size) == at).count();
    if users > 1 {
        let copy = db.tire_size[at];
        db.tire_size.push(copy);
        at = db.tire_size.len() - 1;
        let n = u16::try_from(at).map_err(full)?;
        if front {
            db.tires_front[tires].size = n;
        } else {
            db.tires_rear[tires].size = n;
        }
    }
    db.tire_size[at].set(&e.field, e.value).map_err(|x| x.0)
}

fn row_comment(name: &str, f: &RowField) -> String {
    let mut s = f.doc.trim_end_matches('.').to_string();
    match (f.scale, f.unit) {
        (Some(scale), unit) if !unit.is_empty() => {
            let real = text::number(((f.value as f64 * scale) * 1e6).round() / 1e6);
            s.push_str(&format!("; one step is {} {unit} ({real} {unit})", text::number(scale)));
        }
        (None, unit) if !unit.is_empty() => s.push_str(&format!("; {unit}")),
        _ => {}
    }
    let (lo, hi) = row_range(name, f);
    s.push_str(&format!(", {lo}..{hi}"));
    s
}

fn row_lines(slots: &[Slot<'_>]) -> Vec<(Out, RowField)> {
    let mut out = Vec::new();
    for (slot, row) in slots {
        for f in row.fields() {
            if plumbing(slot, f.name) {
                continue;
            }
            let name = format!("{slot}.{}", f.name);
            let comment = row_comment(&name, &f);
            out.push((Out { name, value: Some(f.value.to_string()), comment }, f));
        }
    }
    out
}

/// What a GT2 car's stock rows hold, for its identity: `slot.field=value` a line, the fields a mod can set. No
/// comment, limit or unit is in it, so the wording of `specs.txt` can change and the car stays the same car.
pub(crate) fn rows_identity(slots: &[Slot<'_>]) -> String {
    let mut s = String::new();
    for (slot, row) in slots {
        for f in row.fields().into_iter().filter(|f| !plumbing(slot, f.name)) {
            s.push_str(&format!("{slot}.{}={}\n", f.name, f.value));
        }
    }
    s
}

/// Whether the line `name` of `specs.txt` holds text (a `#` in it is part of the value, not a comment).
pub(crate) fn text_line(name: &str) -> bool {
    NAME_LISTS.iter().any(|w| name.strip_prefix(w).is_some_and(|r| r.starts_with('.'))) || leaf_of(name) == Some(Leaf::Text)
}

/// `specs.txt` of a GT2 car: its names, year and price, then its own stock rows as GT2 stores them.
pub fn rows_export(car: &Car, slots: &[Slot<'_>]) -> String {
    let mut lines = record_lines(car, false);
    lines.extend(row_lines(slots).into_iter().map(|l| l.0));
    print(format!("{HEAD} {} rows", car.id), &lines)
}

/// The lines of a GT2 car's `text` that differ from a fresh export: the name, year and price lines, and the rows'.
pub fn rows_diff(
    car: &Car,
    slots: &[Slot<'_>],
    text: &str,
    file: &str,
    faults: &mut Faults,
) -> (Vec<FieldEdit>, Vec<RowEdit>) {
    let l = text::Lines::parse(text);
    if !head_ok(&l, &car.id, true, file, faults) {
        return (Vec::new(), Vec::new());
    }
    let mut taken = Default::default();
    let fields = record_diff(&l, &record_lines(car, false), file, faults, &mut taken, false);
    let fresh = row_lines(slots);
    let by_name: BTreeMap<&str, &RowField> = fresh.iter().map(|(o, f)| (o.name.as_str(), f)).collect();
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for line in &l.lines {
        let Some(f) = by_name.get(line.name.as_str()) else { continue };
        taken.insert(line.name.clone());
        if !seen.insert(line.name.as_str()) {
            faults.error(file, format!("line {}: {} is set twice. Keep one line.", line.no, line.name));
            continue;
        }
        let t = text::plain(&line.rest);
        if t == f.value.to_string() {
            continue;
        }
        let Ok(v) = t.parse::<i64>() else {
            faults.error(file, format!("line {}: {}: '{}' is not a whole number.", line.no, line.name, short(t)));
            continue;
        };
        let (lo, hi) = row_range(&line.name, f);
        if let Some(why) = range_fault(&line.name, t, v as f64, lo as f64, hi as f64, "") {
            faults.error(file, format!("line {}: {why}", line.no));
            continue;
        }
        let (slot, field) = line.name.split_once('.').unwrap_or((line.name.as_str(), ""));
        rows.push(RowEdit {
            slot: slot.to_string(),
            field: field.to_string(),
            value: v,
        });
    }
    for (o, _) in &fresh {
        if !seen.contains(o.name.as_str()) {
            faults.error(file, format!("{} is missing. A value cannot be removed; put the line back.", o.name));
        }
    }
    // A count that was changed brings rows into use that were filler before: those are checked as changed ones.
    let now = |name: &str| -> Option<i64> {
        let (slot, field) = name.split_once('.')?;
        let edit = rows.iter().find(|e| e.slot == slot && e.field == field).map(|e| e.value);
        edit.or_else(|| by_name.get(name).map(|f| f.value))
    };
    let changed = |name: &str| name.split_once('.').is_some_and(|(slot, field)| rows.iter().any(|e| e.slot == slot && e.field == field));
    // (a box that is adjustable no more drives on its own ratios: filler among them comes into use too)
    let own_gears = changed("gear.adjustable") && now("gear.adjustable") == Some(0);
    let counted = [
        ("gear.n_gears", "gear.ratio", 1, ROW_RATIO.0, ROW_RATIO.1, own_gears),
        ("engine.n_points", "engine.torque", 0, 0, TORQUE_STEPS, false),
    ];
    for (count, item, first, lo, hi, also) in counted {
        if !changed(count) && !also {
            continue;
        }
        let by = if changed(count) { count } else { "gear.adjustable" };
        for k in first..first + now(count).unwrap_or(0).clamp(0, 16) {
            let name = format!("{item}{k}");
            if let Some(v) = now(&name).filter(|v| *v < lo || *v > hi) {
                faults.error(file, format!("{by} brings {name} = {v} into use: set it inside {lo}..{hi}."));
            }
        }
    }
    // Gears a race does not use: an adjustable box takes its ratios from the top speed setting.
    if now("gear.adjustable").is_some_and(|a| a != 0) && now("gear.auto_level").is_some_and(|a| a != 0) {
        for e in rows.iter().filter(|e| e.slot == "gear" && (e.field.starts_with("ratio") || e.field.starts_with("final_"))) {
            let name = format!("gear.{}", e.field);
            let no = l.get(&name).map_or(0, |x| x.no);
            faults.warning(file, format!("line {no}: {name}: {GEARS_FROM_LEVEL} Set gear.adjustable to 0 to use your own."));
        }
    }
    strays(&l, &taken, file, faults);
    (fields, rows)
}

#[cfg(test)]
pub(crate) mod tests;
