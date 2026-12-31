//! `assets/parts/exclusives.yaml`: the dealer exclusives, named parts made for one model line and sold at its maker's
//! dealer.
//!
//! The file starts with `version: 1` and holds `lines`. A line has its `key` (three capitals or digits, as a part's
//! serial writes it), the `dealer` (a maker id), a `name`, its `cars` (content IDs) and three `parts`. A part has a
//! `name`, the part `kind` it is, its `stage`, the `license` it takes (`B`, `A` or `IA`), its `price` (lowest and
//! highest over the line's cars) and its `mods`. A mod has its serial `key` (one capital or digit), the `effect` it
//! changes (one of [`EFFECTS`]) and its `range`: the amount at step 0 and at step 31.
//!
//! [`read`] checks the file and gives the lines. An error names the file and the line.

use std::path::Path;

use serde::Deserialize;

use crate::yaml::{self, Spanned};

/// The folder under the assets folder.
pub const FOLDER: &str = "parts";
/// The file in [`FOLDER`].
pub(crate) const FILE: &str = "exclusives.yaml";
/// The schema version the file is written in.
pub(crate) const VERSION: u32 = 1;
/// The parts a line has.
pub(crate) const PARTS: usize = 3;
/// The licenses a part can take.
pub(crate) const LICENSES: [&str; 3] = ["B", "A", "IA"];
/// The effects a mod can name.
pub(crate) const EFFECTS: [&str; 42] = [
    "peak_power",
    "low_torque",
    "all_torque",
    "band",
    "rev_limit",
    "rev_response",
    "boost",
    "spool",
    "lag",
    "shift_time",
    "lsd_lock",
    "setting_range",
    "brake_balance_range",
    "roll_stiffness",
    "center_of_gravity",
    "unsprung_weight",
    "weight",
    "tire_grip",
    "tire_wear",
    "warm_up",
    "band_share",
    "rev_limit_share",
    "spool_share",
    "low_revs",
    "middle_revs",
    "high_revs",
    "ballast_weight",
    "ballast_place",
    "front_roll",
    "rear_roll",
    "front_downforce",
    "rear_downforce",
    "drag",
    "final_drive",
    "wheel_inertia",
    "asc_early",
    "asc_hard",
    "tcs_early",
    "tcs_hard",
    "brake_bias",
    "yaw_force",
    "limiter",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: Spanned<u32>,
    lines: Vec<LineRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineRow {
    key: Spanned<String>,
    dealer: Spanned<String>,
    name: String,
    cars: Vec<Spanned<String>>,
    parts: Spanned<Vec<PartRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    name: String,
    kind: Spanned<String>,
    stage: u8,
    license: Spanned<String>,
    price: Spanned<[u32; 2]>,
    mods: Vec<ModRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModRow {
    key: Spanned<String>,
    effect: Spanned<String>,
    range: [i32; 2],
}

/// A model line and what its dealer sells for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Its three characters in a serial.
    pub key: String,
    /// The maker whose dealer sells the parts.
    pub dealer: String,
    pub name: String,
    /// Its cars, by content ID.
    pub cars: Vec<String>,
    /// [`PARTS`] parts.
    pub parts: Vec<Part>,
}

/// One exclusive part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    /// The part kind it is (`turbo`, `lsd`).
    pub kind: String,
    pub stage: u8,
    /// One of [`LICENSES`].
    pub license: String,
    /// Its lowest and highest price over the line's cars.
    pub price: (u32, u32),
    pub mods: Vec<Mod>,
}

/// One modifier of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mod {
    /// Its letter in a serial.
    pub key: char,
    /// One of [`EFFECTS`].
    pub effect: String,
    /// The amount at step 0 and at step 31.
    pub range: (i32, i32),
}

/// The lines of the file in `dir` (the assets folder's [`FOLDER`]), checked. Any other file in `dir` is an error.
pub fn read(dir: &Path) -> Result<Vec<Line>, String> {
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let p = e.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if p.file_name().and_then(|n| n.to_str()) != Some(FILE) {
            return Err(format!("{}: not a file of {FOLDER}/ (it holds {FILE} only)", p.display()));
        }
    }
    let path = dir.join(FILE);
    let file: File = yaml::read(&path).map_err(|e| e.to_string())?;
    lines(&path.display().to_string(), file)
}

/// The lines of YAML `text`, checked; `name` is the file the errors name.
#[cfg(test)]
pub(crate) fn from_str(name: &str, text: &str) -> Result<Vec<Line>, String> {
    lines(name, yaml::from_str(name, text).map_err(|e| e.to_string())?)
}

fn lines(name: &str, file: File) -> Result<Vec<Line>, String> {
    let mut errors: Vec<String> = Vec::new();
    let mut at = |l: &serde_saphyr::Location, what: String| {
        errors.push(format!("{name}:{}:{}: {what}", l.line(), l.column()));
    };
    if file.version.value != VERSION {
        at(&file.version.referenced, format!("version {}: this build reads version {VERSION}", file.version.value));
    }
    let id = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let mut keys: Vec<&str> = Vec::new();
    let mut cars: Vec<&str> = Vec::new();
    for l in &file.lines {
        let k = l.key.value.as_str();
        if k.len() != 3 || !k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
            at(&l.key.referenced, format!("key `{k}`: not three capitals or digits"));
        }
        if keys.contains(&k) {
            at(&l.key.referenced, format!("line {k} again"));
        }
        keys.push(k);
        if !id(&l.dealer.value) {
            at(&l.dealer.referenced, format!("dealer `{}`: not a maker id", l.dealer.value));
        }
        for c in &l.cars {
            if !id(&c.value) {
                at(&c.referenced, format!("car `{}`: not a content ID", c.value));
            }
            if cars.contains(&c.value.as_str()) {
                at(&c.referenced, format!("car {} is in a line already", c.value));
            }
            cars.push(&c.value);
        }
        if l.parts.value.len() != PARTS {
            at(&l.parts.referenced, format!("line {k}: {} parts, not {PARTS}", l.parts.value.len()));
        }
        let mut kinds: Vec<&str> = Vec::new();
        for p in &l.parts.value {
            if !word(&p.kind.value) {
                at(&p.kind.referenced, format!("kind `{}`: not a part kind", p.kind.value));
            }
            if kinds.contains(&p.kind.value.as_str()) {
                at(&p.kind.referenced, format!("line {k}: a second {}", p.kind.value));
            }
            kinds.push(&p.kind.value);
            if !LICENSES.contains(&p.license.value.as_str()) {
                at(&p.license.referenced, format!("license `{}`: not B, A or IA", p.license.value));
            }
            if p.price.value[0] > p.price.value[1] {
                at(&p.price.referenced, "price: the lowest is above the highest".to_string());
            }
            let mut seen: Vec<&str> = Vec::new();
            for m in &p.mods {
                let key = m.key.value.as_str();
                if key.len() != 1 || !key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
                    at(&m.key.referenced, format!("key `{key}`: not one capital or digit"));
                }
                if seen.contains(&key) {
                    at(&m.key.referenced, format!("{}: key {key} again", p.name));
                }
                seen.push(key);
                if !EFFECTS.contains(&m.effect.value.as_str()) {
                    at(&m.effect.referenced, format!("effect `{}`: not an effect", m.effect.value));
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let a_mod = |m: ModRow| Mod {
        key: m.key.value.chars().next().unwrap_or(' '),
        effect: m.effect.value,
        range: (m.range[0], m.range[1]),
    };
    let part = |p: PartRow| Part {
        name: p.name,
        kind: p.kind.value,
        stage: p.stage,
        license: p.license.value,
        price: (p.price.value[0], p.price.value[1]),
        mods: p.mods.into_iter().map(a_mod).collect(),
    };
    let line = |l: LineRow| Line {
        key: l.key.value,
        dealer: l.dealer.value,
        name: l.name,
        cars: l.cars.into_iter().map(|c| c.value).collect(),
        parts: l.parts.value.into_iter().map(part).collect(),
    };
    Ok(file.lines.into_iter().map(line).collect())
}

#[cfg(test)]
mod tests;
