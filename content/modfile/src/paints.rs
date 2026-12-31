//! `paints.txt`: a car's paints (name, code, color chip), the palettes of its palette pictures (GT1, GT2) and its
//! lit colors under each paint (GT3, GT4), one `name = value` a line.
//!
//! ```text
//! gtl-paints 1 gt2-nr34n
//! paint.0.name = Bayside Blue
//! paint.0.code = TV2
//! paint.0.chip = 1c3fa0
//! # a new paint: paint.<next number>.from = <the paint it starts as a copy of>
//! paint.12.from = 0
//! paint.12.name = Sunset Orange
//! palette.0.0 = 000000ff 1c3fa0ff ...       (texture, palette: rrggbbaa a color)
//! lit.0.3.diffuse = 0.11 0.25 0.63 1        (table, lighting material: r g b a)
//! lit.0.3.shininess = 48
//! ```
//!
//! A paint keeps its number for the whole file: removing paint 3's lines removes paint 3 and paint 4 stays
//! `paint.4`. At least one paint stays. A new paint takes the next number, starts as a copy of another (its
//! pictures, palettes, lit table and chip), and from there is edited like any paint.

use std::collections::{BTreeMap, BTreeSet};

use ovol::models::records::car::{Car, LitMaterial, MeshSet, Paint};
use ovol::models::records::material::Material;
use ovol::models::records::texture::{Pixels, TexRef, TexSet};

use crate::manifest::short;
use crate::{Faults, text};

/// The file's name in a car's folder.
pub(crate) const FILE: &str = "paints.txt";
/// The first line's start; the car's ID follows.
pub(crate) const HEAD: &str = "gtl-paints 1";
/// The most paints a car may have.
pub(crate) const MAX_PAINTS: usize = 64;

/// A term of a lighting material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    /// Multiplies the lights' ambient color.
    Ambient,
    /// Multiplies the lights' diffuse color: the paint's color on a body material.
    Diffuse,
    /// Multiplies the lights' specular color.
    Specular,
    /// Added.
    Emission,
    /// The specular exponent (one number).
    Shininess,
}

impl Term {
    const ALL: [Term; 5] = [Term::Ambient, Term::Diffuse, Term::Specular, Term::Emission, Term::Shininess];

    /// The word in the file.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Term::Ambient => "ambient",
            Term::Diffuse => "diffuse",
            Term::Specular => "specular",
            Term::Emission => "emission",
            Term::Shininess => "shininess",
        }
    }

    fn of(word: &str) -> Option<Term> {
        Term::ALL.into_iter().find(|t| t.word() == word)
    }

    fn get(self, m: &LitMaterial) -> Vec<f32> {
        match self {
            Term::Ambient => m.ambient.to_vec(),
            Term::Diffuse => m.diffuse.to_vec(),
            Term::Specular => m.specular.to_vec(),
            Term::Emission => m.emission.to_vec(),
            Term::Shininess => vec![m.shininess],
        }
    }

    fn set(self, m: &mut LitMaterial, v: &[f32]) -> Result<(), String> {
        let four = |v: &[f32]| <[f32; 4]>::try_from(v).map_err(|_| "four numbers wanted".to_string());
        match self {
            Term::Ambient => m.ambient = four(v)?,
            Term::Diffuse => m.diffuse = four(v)?,
            Term::Specular => m.specular = four(v)?,
            Term::Emission => m.emission = four(v)?,
            Term::Shininess => m.shininess = *v.first().filter(|_| v.len() == 1).ok_or("one number wanted")?,
        }
        Ok(())
    }
}

/// One change to a car's paints. Paints are numbered as in the base car; new ones follow.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintOp {
    /// A new paint, the next number, as a copy of paint `from`.
    Add {
        /// The paint it starts as a copy of.
        from: u32,
    },
    /// A paint's name.
    Name {
        /// The paint.
        paint: u32,
        /// Its new name.
        name: String,
    },
    /// A paint's code.
    Code {
        /// The paint.
        paint: u32,
        /// Its new code.
        code: String,
    },
    /// A paint's color chip.
    Chip {
        /// The paint.
        paint: u32,
        /// Red, green, blue.
        rgb: [u8; 3],
    },
    /// A palette of a palette picture.
    Palette {
        /// The texture.
        texture: u32,
        /// The palette.
        palette: u32,
        /// Its colors, RGBA, as many as it had.
        colors: Vec<[u8; 4]>,
    },
    /// A term of a lighting material under a paint's table.
    Lit {
        /// The night set's tables (else the body's).
        night: bool,
        /// The table (a paint's variant less one).
        table: u32,
        /// The lighting material.
        material: u32,
        /// Which term.
        term: Term,
        /// Its numbers (four; one for the shininess).
        value: Vec<f32>,
    },
}

fn hex(c: &[u8]) -> String {
    c.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (k, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(k * 2..k * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// A palette color: `rrggbbaa`, or `rrggbb` (solid).
fn color(s: &str) -> Option<[u8; 4]> {
    unhex::<4>(s).or_else(|| unhex::<3>(s).map(|c| [c[0], c[1], c[2], 255]))
}

/// The table a paint's variant reads (variant 0 and 1 both read table 0).
fn table_of(variant: u32) -> usize {
    variant.saturating_sub(1) as usize
}

/// The texture a material draws under `variant`: the variant's, else the base one (the renderer's rule).
fn pick(base: Option<TexRef>, variants: &[TexRef], variant: u32) -> Option<TexRef> {
    match variant {
        0 => base,
        v => variants.get(v as usize - 1).copied().or(base),
    }
}

fn sets(car: &Car) -> Vec<&MeshSet> {
    std::iter::once(&car.visual.body).chain(car.visual.night.as_ref()).collect()
}

/// The palette pictures paint `paint` is painted in, as file names.
fn pictures(car: &Car, textures: &TexSet, paint: &Paint) -> Vec<String> {
    let mut out = BTreeSet::new();
    for set in sets(car) {
        for m in &set.materials {
            let refs = [
                pick(m.texture, &m.variants, paint.variant),
                m.alt.as_ref().and_then(|a| pick(a.texture.or(m.texture), &a.variants, paint.variant)),
            ];
            for r in refs.into_iter().flatten() {
                if matches!(textures.textures.get(r.texture as usize).map(|t| &t.pixels), Some(Pixels::Palette { .. })) {
                    out.insert(crate::texture::file_name(r.texture, Some(r.palette)));
                }
            }
        }
    }
    out.into_iter().collect()
}

/// A line of the file: its name, its value and a comment line to print above it.
struct Out {
    name: String,
    value: String,
    above: Option<String>,
}

fn lines(car: &Car, textures: &TexSet) -> Vec<Out> {
    let mut out = Vec::new();
    let mut push = |name: String, value: String, above: Option<String>| out.push(Out { name, value, above });
    for (k, p) in car.visual.paints.iter().enumerate() {
        let mut note = Vec::new();
        let pics = pictures(car, textures, p);
        if !pics.is_empty() {
            note.push(format!("painted in {}", pics.join(", ")));
        }
        if car.paint_lighting.as_ref().is_some_and(|l| !l.body.is_empty()) {
            note.push(format!("lit table {}", table_of(p.variant)));
        }
        let above = (!note.is_empty()).then(|| format!("paint {k}: {}", note.join("; ")));
        push(format!("paint.{k}.name"), text::escape(&p.name), above);
        push(format!("paint.{k}.code"), text::escape(&p.code), None);
        if let Some(chip) = car.paint_swatches.as_ref().and_then(|s| s.get(k)) {
            push(format!("paint.{k}.chip"), hex(chip), None);
        }
    }
    for (t, tex) in textures.textures.iter().enumerate() {
        if let Pixels::Palette { palettes, .. } = &tex.pixels {
            for (p, pal) in palettes.iter().enumerate() {
                let value = pal.iter().map(|c| hex(c)).collect::<Vec<_>>().join(" ");
                let above = (p == 0).then(|| format!("texture {t}: its palettes, rrggbbaa a color"));
                push(format!("palette.{t}.{p}"), value, above);
            }
        }
    }
    if let Some(l) = &car.paint_lighting {
        for (word, tables) in [("lit", &l.body), ("night_lit", &l.night)] {
            for (t, table) in tables.iter().enumerate() {
                for (k, m) in table.iter().enumerate() {
                    for term in Term::ALL {
                        let value = term
                            .get(m)
                            .iter()
                            .map(|x| text::number(f64::from(*x)))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let above = (t == 0 && k == 0 && term == Term::Ambient)
                            .then(|| format!("{word}: table, lighting material, term = r g b a (0..1); shininess 0..128"));
                        push(format!("{word}.{t}.{k}.{}", term.word()), value, above);
                    }
                }
            }
        }
    }
    out
}

/// `paints.txt` of a car.
pub fn export(car: &Car, textures: &TexSet) -> String {
    let mut s = format!("{HEAD} {}\n", car.id);
    s.push_str("# a new paint: paint.<next number>.from = <the paint it starts as a copy of>\n");
    for l in lines(car, textures) {
        if let Some(a) = &l.above {
            s.push_str(&format!("# {a}\n"));
        }
        s.push_str(&format!("{} = {}\n", l.name, l.value));
    }
    s
}

/// Whether the line `name` of `paints.txt` holds text (a `#` in it is part of the value, not a comment).
pub(crate) fn text_line(name: &str) -> bool {
    matches!(name.split('.').collect::<Vec<_>>().as_slice(), ["paint", _, "name" | "code"])
}

/// The names of the lines `paints.txt` of a car has.
pub fn line_names(car: &Car, textures: &TexSet) -> BTreeSet<String> {
    lines(car, textures).into_iter().map(|o| o.name).collect()
}

/// The paints the file `text` adds to `car`: what each `paint.N.from` line copies, N from the car's count on
/// with no gap (the lines [`diff`] takes as new paints). A line that names no paint of the car ends the list.
pub(crate) fn new_paints(car: &Car, text: &str) -> Vec<u32> {
    let l = text::Lines::parse(text);
    let count = car.visual.paints.len();
    let mut out = Vec::new();
    while out.len() < MAX_PAINTS {
        let from = l.get(&format!("paint.{}.from", count + out.len())).and_then(|line| text::plain(&line.rest).parse::<u32>().ok());
        match from {
            Some(from) if (from as usize) < count => out.push(from),
            _ => break,
        }
    }
    out
}

/// The car and its textures with the new paints `from` (each a copy of that paint), as [`diff`] reads every
/// other line against.
pub fn with_new(car: &Car, textures: &TexSet, from: &[u32]) -> Result<(Car, TexSet), String> {
    let (mut car, mut textures) = (car.clone(), textures.clone());
    for f in from {
        add(&mut car, &mut textures, *f)?;
    }
    Ok((car, textures))
}

/// The first palette of the new group that is a copy of group `r` of its texture: the palettes the group's faces
/// read (the bands in use), added at the texture's end. A true-color texture has no groups: `r` as it is.
fn regroup(car: &Car, textures: &mut TexSet, r: TexRef, done: &mut BTreeMap<(u32, u16), u16>) -> Result<TexRef, String> {
    let Some(t) = textures.textures.get_mut(r.texture as usize) else {
        return Ok(r);
    };
    let Pixels::Palette { palettes, .. } = &mut t.pixels else {
        return Ok(r);
    };
    if let Some(p) = done.get(&(r.texture, r.palette)) {
        return Ok(TexRef {
            texture: r.texture,
            palette: *p,
        });
    }
    let mut top = 0u16;
    for set in sets(car) {
        for mesh in &set.meshes {
            for range in &mesh.ranges {
                let uses = set.materials.get(range.material as usize).is_some_and(|m| {
                    m.texture.iter().chain(&m.variants).any(|x| *x == r)
                        || m.alt.iter().any(|a| a.texture.iter().chain(&a.variants).any(|x| *x == r))
                });
                if uses {
                    top = top.max(range.band);
                }
            }
        }
    }
    let first = palettes.len();
    let at = u16::try_from(first).map_err(|_| "a picture has too many palettes for another paint".to_string())?;
    if first + usize::from(top) + 1 > usize::from(u16::MAX) {
        return Err("a picture has too many palettes for another paint".to_string());
    }
    for band in 0..=usize::from(top) {
        let from = usize::from(r.palette) + band;
        let copy = palettes.get(from).or(palettes.first()).cloned().ok_or("a palette picture with no palette")?;
        palettes.push(copy);
    }
    done.insert((r.texture, r.palette), at);
    Ok(TexRef {
        texture: r.texture,
        palette: at,
    })
}

/// Adds a paint that is a copy of paint `from`, with palette groups, a lit table and a chip of its own.
fn add(car: &mut Car, textures: &mut TexSet, from: u32) -> Result<(), String> {
    let src = car
        .visual
        .paints
        .get(from as usize)
        .cloned()
        .ok_or_else(|| format!("there is no paint {from} to copy"))?;
    if car.visual.paints.len() >= MAX_PAINTS {
        return Err(format!("a car has at most {MAX_PAINTS} paints"));
    }
    // The new variant is past every paint's, every material's list and every lit table, so nothing else reads
    // it and nothing there is lost.
    let lists = |m: &Material| {
        let alt = m.alt.as_ref().map(|a| a.variants.len()).unwrap_or(0);
        let light = m.light.as_ref().map(|l| l.variants.len().max(l.alt_variants.len())).unwrap_or(0);
        m.variants.len().max(alt).max(light)
    };
    let longest = sets(car).iter().flat_map(|s| s.materials.iter()).map(lists).max().unwrap_or(0);
    let tables = car.paint_lighting.as_ref().map_or(0, |l| l.body.len().max(l.night.len()));
    let top = car.visual.paints.iter().map(|p| p.variant).max().unwrap_or(0).max(longest.max(tables) as u32);
    let new = top.checked_add(1).filter(|v| *v <= 4096).ok_or("too many paint variants")?;
    let slot = new as usize - 1;
    let mut done = BTreeMap::new();
    // First what each material's new variant points at (palette groups copied), then the lists are grown.
    let frozen = car.clone();
    let mut grow = |set: &mut MeshSet, textures: &mut TexSet| -> Result<(), String> {
        for m in &mut set.materials {
            if !m.variants.is_empty()
                && let Some(base) = m.texture.or(m.variants.first().copied())
            {
                let at = pick(m.texture, &m.variants, src.variant).unwrap_or(base);
                let at = regroup(&frozen, textures, at, &mut done)?;
                m.variants.resize(slot, base);
                m.variants.push(at);
            }
            let texture = m.texture;
            if let Some(a) = &mut m.alt
                && !a.variants.is_empty()
                && let Some(base) = a.texture.or(texture).or(a.variants.first().copied())
            {
                let at = pick(a.texture.or(texture), &a.variants, src.variant).unwrap_or(base);
                let at = regroup(&frozen, textures, at, &mut done)?;
                a.variants.resize(slot, base);
                a.variants.push(at);
            }
            if let Some(l) = &mut m.light {
                // The masks follow the layout, which is the copied paint's.
                if !l.variants.is_empty()
                    && let Some(base) = l.texture.or(l.variants.first().copied())
                {
                    let at = pick(l.texture, &l.variants, src.variant).unwrap_or(base);
                    l.variants.resize(slot, base);
                    l.variants.push(at);
                }
                if !l.alt_variants.is_empty()
                    && let Some(base) = l.alt.or(l.alt_variants.first().copied())
                {
                    let at = pick(l.alt, &l.alt_variants, src.variant).unwrap_or(base);
                    l.alt_variants.resize(slot, base);
                    l.alt_variants.push(at);
                }
            }
        }
        Ok(())
    };
    grow(&mut car.visual.body, textures)?;
    if let Some(night) = &mut car.visual.night {
        grow(night, textures)?;
    }
    if let Some(l) = &mut car.paint_lighting {
        for tables in [&mut l.body, &mut l.night] {
            if let Some(first) = tables.first().cloned() {
                let copy = tables.get(table_of(src.variant)).cloned().unwrap_or_else(|| first.clone());
                tables.resize(slot, first);
                tables.push(copy);
            }
        }
    }
    if let Some(s) = &mut car.paint_swatches {
        let chip = s.get(from as usize).copied().unwrap_or([128, 128, 128]);
        s.push(chip);
    }
    car.visual.paints.push(Paint {
        name: src.name,
        code: src.code,
        variant: new,
    });
    Ok(())
}

/// Puts paint changes on a car and its textures, in order.
pub(crate) fn apply(car: &mut Car, textures: &mut TexSet, ops: &[PaintOp]) -> Result<(), String> {
    for op in ops {
        let no_paint = |p: &u32| format!("there is no paint {p}");
        match op {
            PaintOp::Add { from } => add(car, textures, *from)?,
            PaintOp::Name { paint, name } => {
                car.visual.paints.get_mut(*paint as usize).ok_or_else(|| no_paint(paint))?.name = name.clone();
            }
            PaintOp::Code { paint, code } => {
                car.visual.paints.get_mut(*paint as usize).ok_or_else(|| no_paint(paint))?.code = code.clone();
            }
            PaintOp::Chip { paint, rgb } => {
                let s = car.paint_swatches.as_mut().ok_or("this car has no color chips")?;
                *s.get_mut(*paint as usize).ok_or_else(|| no_paint(paint))? = *rgb;
            }
            PaintOp::Palette {
                texture,
                palette,
                colors,
            } => {
                let pal = match textures.textures.get_mut(*texture as usize).map(|t| &mut t.pixels) {
                    Some(Pixels::Palette { palettes, .. }) => palettes.get_mut(*palette as usize),
                    _ => None,
                }
                .ok_or_else(|| format!("there is no palette {palette} of texture {texture}"))?;
                if pal.len() != colors.len() {
                    return Err(format!("palette {palette} of texture {texture} holds {} colors", pal.len()));
                }
                pal.clone_from(colors);
            }
            PaintOp::Lit {
                night,
                table,
                material,
                term,
                value,
            } => {
                let l = car.paint_lighting.as_mut().ok_or("this car has no lit colors")?;
                let tables = if *night { &mut l.night } else { &mut l.body };
                let m = tables
                    .get_mut(*table as usize)
                    .and_then(|t| t.get_mut(*material as usize))
                    .ok_or_else(|| format!("there is no lit material {material} in table {table}"))?;
                if value.iter().any(|x| !x.is_finite()) {
                    return Err("a lit color is not a number".to_string());
                }
                term.set(m, value)?;
            }
        }
    }
    Ok(())
}

/// Takes the paints `removed` (numbers as in the car now) out of the car's list, with their chips. At least one
/// paint must stay.
pub(crate) fn remove(car: &mut Car, removed: &[u32]) -> Result<(), String> {
    let gone: BTreeSet<usize> = removed.iter().map(|p| *p as usize).collect();
    if let Some(p) = gone.iter().find(|p| **p >= car.visual.paints.len()) {
        return Err(format!("there is no paint {p}"));
    }
    if gone.len() >= car.visual.paints.len() && !gone.is_empty() {
        return Err("a car keeps at least one paint".to_string());
    }
    let mut k = 0;
    car.visual.paints.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
    if let Some(s) = &mut car.paint_swatches {
        let mut k = 0;
        s.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }
    Ok(())
}

/// What `text` changes against a fresh export of `car`: the paint changes in the order [`apply`] takes them, and
/// the paints removed (for [`remove`], after everything else). Problems go to `faults` under `file`.
pub(crate) fn diff(
    car: &Car,
    textures: &TexSet,
    text: &str,
    file: &str,
    faults: &mut Faults,
) -> (Vec<PaintOp>, Vec<u32>) {
    let l = text::Lines::parse(text);
    if l.head != format!("{HEAD} {}", car.id) {
        faults.error(file, format!("this is not the paints file of {}. Export again to get it back.", car.id));
        return (Vec::new(), Vec::new());
    }
    for (no, t) in &l.stray {
        faults.error(file, format!("line {no}: '{}' is not 'name = value'.", short(t)));
    }
    let mut by_name: BTreeMap<&str, &text::Line> = BTreeMap::new();
    for line in &l.lines {
        if by_name.insert(line.name.as_str(), line).is_some() {
            faults.error(file, format!("line {}: {} is set twice. Keep one line.", line.no, short(&line.name)));
        }
    }
    let count = car.visual.paints.len();
    // New paints: `paint.N.from`, N from the count on with no gap.
    let mut ops = Vec::new();
    let mut after = car.clone();
    let mut after_tex = textures.clone();
    let mut n = count;
    while let Some(line) = by_name.get(format!("paint.{n}.from").as_str()) {
        let t = text::plain(&line.rest);
        match t.parse::<u32>() {
            Ok(from) if (from as usize) < count => match add(&mut after, &mut after_tex, from) {
                Ok(()) => ops.push(PaintOp::Add { from }),
                Err(why) => {
                    faults.error(file, format!("line {}: paint {n} cannot be added: {why}.", line.no));
                    return (Vec::new(), Vec::new());
                }
            },
            _ => {
                faults.error(
                    file,
                    format!("line {}: paint {n} is copied from paint {}, which is not there.", line.no, short(t)),
                );
                return (Vec::new(), Vec::new());
            }
        }
        n += 1;
    }
    // Removed paints: every line of a base paint gone.
    let mut removed = Vec::new();
    for k in 0..count {
        let have = ["name", "code", "chip"]
            .iter()
            .filter(|f| by_name.contains_key(format!("paint.{k}.{f}").as_str()))
            .count();
        if have == 0 {
            removed.push(k as u32);
        }
    }
    if removed.len() >= n {
        faults.error(file, "no paint is left. A car keeps at least one paint.");
        return (Vec::new(), Vec::new());
    }
    // Every other line against the car with its new paints.
    let fresh = lines(&after, &after_tex);
    let base_lines = if n > count { lines(car, textures) } else { Vec::new() };
    let base_names: BTreeSet<&str> = if n > count {
        base_lines.iter().map(|o| o.name.as_str()).collect()
    } else {
        fresh.iter().map(|o| o.name.as_str()).collect()
    };
    let known: BTreeMap<&str, &str> = fresh.iter().map(|o| (o.name.as_str(), o.value.as_str())).collect();
    for o in &fresh {
        let gone = o
            .name
            .strip_prefix("paint.")
            .and_then(|r| r.split('.').next())
            .and_then(|k| k.parse::<u32>().ok())
            .is_some_and(|k| removed.contains(&k));
        if !gone && !by_name.contains_key(o.name.as_str()) {
            // A new paint's lines (its name, its palettes, its lit table) may be left out: it keeps what it
            // copied.
            let new = !base_names.contains(o.name.as_str());
            if !new {
                faults.error(file, format!("{} is missing. A value cannot be removed; put the line back.", o.name));
            }
        }
    }
    // The changes come out in the order of the car's own lines, wherever the player put a line: the same
    // changes are the same list (a mod file's lines are in the car's order).
    let place: BTreeMap<&str, usize> = fresh.iter().enumerate().map(|(k, o)| (o.name.as_str(), k)).collect();
    let mut in_order: Vec<&text::Line> = l.lines.iter().collect();
    in_order.sort_by_key(|line| (place.get(line.name.as_str()).copied().unwrap_or(usize::MAX), line.no));
    for line in in_order {
        let name = line.name.as_str();
        let parts: Vec<&str> = name.split('.').collect();
        let Some(old) = known.get(name) else {
            if !matches!(parts.as_slice(), ["paint", _, "from"]) {
                faults.error(file, format!("line {}: no such line '{}'.", line.no, short(name)));
            } else if parts[1].parse::<usize>().is_ok_and(|k| k < count || k >= n) {
                faults.error(
                    file,
                    format!("line {}: a new paint takes the next number, {n}.", line.no),
                );
            }
            continue;
        };
        let num = |k: usize| parts.get(k).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        let op = match parts.as_slice() {
            ["paint", _, field @ ("name" | "code")] => {
                if line.rest.trim() == *old {
                    continue;
                }
                let value = text::unescape(line.rest.trim());
                if value.len() > 100 || value.chars().any(char::is_control) {
                    faults.error(file, format!("line {}: {name} is over 100 letters or has a letter that cannot be shown.", line.no));
                    continue;
                }
                if *field == "name" {
                    PaintOp::Name { paint: num(1), name: value }
                } else {
                    PaintOp::Code { paint: num(1), code: value }
                }
            }
            ["paint", _, "chip"] => {
                let t = text::plain(&line.rest);
                if t == *old {
                    continue;
                }
                match unhex::<3>(t) {
                    Some(rgb) => PaintOp::Chip { paint: num(1), rgb },
                    None => {
                        faults.error(file, format!("line {}: {name}: '{}' is not a color. Write it like ff7a1a.", line.no, short(t)));
                        continue;
                    }
                }
            }
            ["palette", _, _] => {
                let t = text::plain(&line.rest);
                if t.split_whitespace().eq(old.split_whitespace()) {
                    continue;
                }
                let want = old.split_whitespace().count();
                let colors: Option<Vec<[u8; 4]>> = t.split_whitespace().take(257).map(color).collect();
                match colors {
                    Some(c) if c.len() == want => PaintOp::Palette {
                        texture: num(1),
                        palette: num(2),
                        colors: c,
                    },
                    Some(c) => {
                        faults.error(file, format!("line {}: {name}: {} colors, the palette holds {want}.", line.no, c.len()));
                        continue;
                    }
                    None => {
                        faults.error(file, format!("line {}: {name}: a color here is not rrggbb or rrggbbaa.", line.no));
                        continue;
                    }
                }
            }
            [word @ ("lit" | "night_lit"), _, _, term] => {
                let t = text::plain(&line.rest);
                if t.split_whitespace().eq(old.split_whitespace()) {
                    continue;
                }
                let Some(term) = Term::of(term) else { continue };
                let want = old.split_whitespace().count();
                let value: Option<Vec<f32>> = t
                    .split_whitespace()
                    .take(5)
                    .map(|x| x.parse::<f32>().ok().filter(|x| x.is_finite()))
                    .collect();
                let top = if term == Term::Shininess { 128.0 } else { 16.0 };
                match value {
                    Some(v) if v.len() == want && v.iter().all(|x| (0.0..=top).contains(x)) => PaintOp::Lit {
                        night: *word == "night_lit",
                        table: num(1),
                        material: num(2),
                        term,
                        value: v,
                    },
                    _ => {
                        faults.error(
                            file,
                            format!("line {}: {name}: {want} number{} from 0 to {top} wanted.", line.no, if want == 1 { "" } else { "s" }),
                        );
                        continue;
                    }
                }
            }
            _ => continue,
        };
        ops.push(op);
    }
    (ops, removed)
}

#[cfg(test)]
pub(crate) mod tests;
