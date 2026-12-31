//! The Edit: what a player's folder changes against a fresh export of the same base item, and that put back on
//! the base records.
//!
//! ```text
//! export(base records)        -> the files of a fresh folder
//! diff(player's files, base)  -> Edit   (only what the player changed)
//! apply(base records, Edit)   -> new records
//! ```
//!
//! An untouched folder gives an empty Edit, and an empty Edit gives the base records again. This version knows a
//! car's `specs.txt`, `paints.txt` and pictures; the model (`car.glb`) is not read back yet.

use std::collections::{BTreeMap, BTreeSet};

use ovol::models::records::car::{Car, MeshSet};
use ovol::models::records::gt2_rows::CarRows;
use ovol::models::records::texture::{Pixels, TexRef, TexSet};

use crate::paints::{self, PaintOp};
use crate::specs::{self, FieldEdit, RowEdit};
use crate::texture::{self, Encode, Notes, Picture, Resized, TexOp};
use crate::{Faults, names};

/// A base car as installed: its record, its textures, and for a GT2 car the game's car rows and the car's row.
#[derive(Clone, Copy)]
pub struct CarBase<'a> {
    /// The car record.
    pub car: &'a Car,
    /// Its textures.
    pub textures: &'a TexSet,
    /// GT2 only: the car database's rows and which car row is this car's.
    pub rows: Option<(&'a CarRows, usize)>,
}

/// What a player changed on one car.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    /// The base car's content ID.
    pub base: String,
    /// Changed lines of `specs.txt`: names, description, spec, facts.
    pub fields: Vec<FieldEdit>,
    /// Changed lines of a GT2 car's rows.
    pub rows: Vec<RowEdit>,
    /// Paint changes, in the order they apply (new paints first).
    pub paints: Vec<PaintOp>,
    /// Picture changes.
    pub textures: Vec<TexOp>,
    /// Paints removed, by their number in the base car (taken out after everything else).
    pub removed_paints: Vec<u32>,
}

impl Edit {
    /// Whether nothing was changed.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
            && self.rows.is_empty()
            && self.paints.is_empty()
            && self.textures.is_empty()
            && self.removed_paints.is_empty()
    }
}

/// The records an Edit gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// The car.
    pub car: Car,
    /// Its textures.
    pub textures: TexSet,
    /// GT2 only: the car rows with this car's changes (a copy of the game's).
    pub rows: Option<CarRows>,
    /// What the pictures needed beyond the plain case.
    pub notes: Notes,
}

fn sets(car: &Car) -> Vec<&MeshSet> {
    std::iter::once(&car.visual.body).chain(car.visual.night.as_ref()).collect()
}

/// A picture of a car: its file, its texture, and its palette group when it is a palette picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pic {
    pub(crate) file: String,
    pub(crate) texture: u32,
    pub(crate) group: Option<u16>,
}

/// Every picture a car's folder holds, in file order: each true-color texture, and each palette group in use.
pub(crate) fn pictures(car: &Car, textures: &TexSet) -> Vec<Pic> {
    pictures_of(&sets(car), textures)
}

/// Every picture of the mesh sets `sets` over `textures`, in file order: each true-color texture, and each
/// palette group a material names.
pub(crate) fn pictures_of(sets: &[&MeshSet], textures: &TexSet) -> Vec<Pic> {
    let mut out = Vec::new();
    for (k, t) in textures.textures.iter().enumerate() {
        if !matches!(t.pixels, Pixels::Palette { .. }) {
            out.push(Pic {
                file: texture::file_name(k as u32, None),
                texture: k as u32,
                group: None,
            });
        }
    }
    for g in texture::groups(sets, textures) {
        out.push(Pic {
            file: texture::file_name(g.texture, Some(g.palette)),
            texture: g.texture,
            group: Some(g.palette),
        });
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

pub(crate) fn picture(car: &Car, textures: &TexSet, p: &Pic) -> Result<Picture, String> {
    picture_of(&sets(car), textures, p)
}

/// Picture `p` of the mesh sets `sets` over `textures`.
pub(crate) fn picture_of(sets: &[&MeshSet], textures: &TexSet, p: &Pic) -> Result<Picture, String> {
    let t = textures
        .textures
        .get(p.texture as usize)
        .ok_or_else(|| format!("no texture {}", p.texture))?;
    match p.group {
        None => texture::decode(t)?.ok_or_else(|| format!("texture {} is a palette picture", p.texture)),
        Some(group) => {
            let r = TexRef {
                texture: p.texture,
                palette: group,
            };
            texture::compose(t, group, &texture::bands(sets, r, t.width, t.height))
        }
    }
}

/// The (palette, index) of each texel of picture `p` ([`texture::keys`]). None for a true-color picture.
pub(crate) fn keys_of(sets: &[&MeshSet], textures: &TexSet, p: &Pic) -> Result<Option<Vec<(u16, u8)>>, String> {
    let t = textures.textures.get(p.texture as usize).ok_or_else(|| format!("no texture {}", p.texture))?;
    match p.group {
        None => Ok(None),
        Some(group) => {
            let r = TexRef { texture: p.texture, palette: group };
            texture::keys(t, group, &texture::bands(sets, r, t.width, t.height)).map(Some)
        }
    }
}

pub(crate) fn keys(car: &Car, textures: &TexSet, p: &Pic) -> Result<Option<Vec<(u16, u8)>>, String> {
    keys_of(&sets(car), textures, p)
}

pub(crate) fn specs_text(base: &CarBase<'_>) -> Result<String, String> {
    match base.rows {
        Some((db, row)) => Ok(specs::rows_export(base.car, &specs::gt2_slots(db, row)?)),
        None => Ok(specs::export(base.car)),
    }
}

/// The files of a car's folder, as (path inside the folder, bytes), in path order: `specs.txt`, `paints.txt` and
/// `textures/*.png`.
pub fn export_car(base: &CarBase<'_>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![
        (paints::FILE.to_string(), paints::export(base.car, base.textures).into_bytes()),
        (specs::FILE.to_string(), specs_text(base)?.into_bytes()),
    ];
    for p in pictures(base.car, base.textures) {
        let pic = picture(base.car, base.textures, &p)?;
        out.push((p.file, texture::png(&pic)?));
    }
    Ok(out)
}

fn text_of<'a>(files: &'a BTreeMap<String, Vec<u8>>, name: &str, at: &str, faults: &mut Faults) -> Option<&'a str> {
    let file = format!("{at}{name}");
    let Some(bytes) = files.get(name) else {
        faults.error(&file, "the file is missing. Export again to get it back.");
        return None;
    };
    if bytes.len() as u64 > names::MAX_TEXT {
        faults.error(&file, format!("the file is over {} MB.", names::MAX_TEXT >> 20));
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Some(s.strip_prefix('\u{feff}').unwrap_or(s)),
        Err(_) => {
            faults.error(&file, "the file is not plain text (UTF-8). Save it as plain text.");
            None
        }
    }
}

/// The picture changes of an item's folder: each picture of `all` in `files` against its fresh one (`fresh`).
/// `stock` names the pictures the base has (another is a new paint's, and may be missing); `unchanged` names the
/// files that are as Export wrote them; `at` is the item's folder and `what` the item's word ("car", "track"), for
/// the fault lines; `resized` counts the memory of pictures of a new size.
pub(crate) fn diff_pictures(
    (all, stock): (&[Pic], &BTreeSet<String>),
    fresh: &dyn Fn(&Pic) -> Result<Picture, String>,
    (files, unchanged): (&BTreeMap<String, Vec<u8>>, &BTreeSet<String>),
    (at, what): (&str, &str),
    faults: &mut Faults,
    resized: &mut u64,
) -> Vec<TexOp> {
    let mut ops = Vec::new();
    for p in all {
        let file = format!("{at}{}", p.file);
        let Some(bytes) = files.get(&p.file) else {
            if stock.contains(&p.file) {
                faults.error(&file, "the file is missing. Export again to get it back.");
            } else {
                faults.warning(&file, "this is a new paint's picture. To paint it, copy the picture of the paint it was made from to this name.");
            }
            continue;
        };
        if unchanged.contains(&p.file) {
            continue;
        }
        let new = match texture::read_png(bytes) {
            Ok(n) => n,
            Err(why) => {
                faults.error(&file, why);
                continue;
            }
        };
        let fresh = match fresh(p) {
            Ok(f) => f,
            Err(why) => {
                faults.error(&file, format!("the game's own picture cannot be read ({why}). Install the game again."));
                continue;
            }
        };
        if (new.width, new.height) != (fresh.width, fresh.height) {
            if p.group.is_some() {
                faults.error(
                    &file,
                    format!(
                        "{} x {}, the {what}'s picture is {} x {}. Keep the size.",
                        new.width, new.height, fresh.width, fresh.height
                    ),
                );
            } else {
                // (a resized picture is kept whole, 4 bytes a texel: all of an item's together have a limit)
                *resized += u64::from(new.width) * u64::from(new.height) * 4;
                if *resized > MAX_RESIZED {
                    faults.error(&file, format!("the resized pictures are over {} MB together. Make this one smaller.", MAX_RESIZED >> 20));
                    continue;
                }
                ops.push(TexOp::Resized(Resized {
                    texture: p.texture,
                    picture: new,
                }));
            }
            continue;
        }
        if let Some(patch) = texture::patch(p.texture, p.group, &fresh, &new) {
            ops.push(TexOp::Patch(patch));
        }
    }
    let known: BTreeSet<&str> = all.iter().map(|p| p.file.as_str()).collect();
    for name in files.keys() {
        if name.starts_with("textures/") && !known.contains(name.as_str()) {
            faults.warning(&format!("{at}{name}"), format!("this is not one of the {what}'s pictures. It is not used."));
        }
    }
    ops
}

/// The most memory a car's resized pictures take together (4 bytes a texel), and from where it is said.
pub const MAX_RESIZED: u64 = 256 << 20;
pub(crate) const BIG_RESIZED: u64 = 64 << 20;

/// What the player's `files` (path inside the car's folder to bytes) change against a fresh export of `base`.
/// A file named in `unchanged` is as Export wrote it (its hash is the manifest's) and is not read. `at` is the
/// car's folder inside the mod (`cars/gt2-nr34n/`), for the fault lines. With an error in `faults` the Edit is not
/// to be used.
pub fn diff_car(
    base: &CarBase<'_>,
    files: &BTreeMap<String, Vec<u8>>,
    unchanged: &BTreeSet<String>,
    at: &str,
    encode: Encode<'_>,
    faults: &mut Faults,
) -> Edit {
    let mut edit = Edit {
        base: base.car.id.clone(),
        ..Edit::default()
    };
    let before = faults.errors();
    let mut resized = 0u64;
    if let Some(text) = text_of(files, specs::FILE, at, faults)
        && !unchanged.contains(specs::FILE)
    {
        let file = format!("{at}{}", specs::FILE);
        match base.rows {
            None => edit.fields = specs::diff(base.car, text, &file, faults),
            Some((db, row)) => match specs::gt2_slots(db, row) {
                Ok(slots) => (edit.fields, edit.rows) = specs::rows_diff(base.car, &slots, text, &file, faults),
                Err(why) => faults.error(&file, format!("this car's rows cannot be read ({why}). Install the game again.")),
            },
        }
    }
    if let Some(text) = text_of(files, paints::FILE, at, faults)
        && !unchanged.contains(paints::FILE)
    {
        let file = format!("{at}{}", paints::FILE);
        (edit.paints, edit.removed_paints) = paints::diff(base.car, base.textures, text, &file, faults);
    }
    if faults.errors() > before {
        return edit;
    }
    // The pictures are read against the car with its new paints (a new paint has palette groups of its own).
    let adds: Vec<PaintOp> = edit.paints.iter().filter(|p| matches!(p, PaintOp::Add { .. })).cloned().collect();
    let (mut car, mut textures) = (base.car.clone(), base.textures.clone());
    if let Err(why) = paints::apply(&mut car, &mut textures, &adds) {
        faults.error(&format!("{at}{}", paints::FILE), format!("a new paint cannot be added ({why})."));
        return edit;
    }
    let stock: BTreeSet<String> = pictures(base.car, base.textures).into_iter().map(|p| p.file).collect();
    let all = pictures(&car, &textures);
    let fresh = |p: &Pic| picture(&car, &textures, p);
    edit.textures = diff_pictures((&all, &stock), &fresh, (files, unchanged), (at, "car"), faults, &mut resized);
    if faults.errors() > before {
        return edit;
    }
    // The Edit is tried on the base: what it cannot do is a fault now, and what it costs is a note.
    match apply_car(base, &edit, encode) {
        Err(why) => faults.error(&format!("{at}{}", specs::FILE), format!("the changes cannot be used ({why}).")),
        Ok(done) => {
            for m in &done.notes.merged {
                faults.warning(
                    &format!("{at}{}", texture::file_name(m.texture, Some(m.group))),
                    format!(
                        "part {} has {} colors, the car's format holds {}. The closest {} are used.",
                        m.band, m.colors, m.holds, m.holds
                    ),
                );
            }
            for t in &done.notes.stored_again {
                let packed = matches!(
                    base.textures.textures.get(*t as usize).map(|x| &x.pixels),
                    Some(Pixels::Bc { .. })
                );
                if packed {
                    faults.warning(
                        &format!("{at}{}", texture::file_name(*t, None)),
                        "the picture was changed and is stored compressed again; fine detail may differ slightly.",
                    );
                }
            }
        }
    }
    if resized > BIG_RESIZED {
        faults.warning(at, format!("the resized pictures take {} MB of memory. Smaller ones load faster.", resized >> 20));
    }
    edit
}

/// The records `edit` gives on `base`. An empty Edit gives the base's own records.
pub fn apply_car(base: &CarBase<'_>, edit: &Edit, encode: Encode<'_>) -> Result<Applied, String> {
    if edit.base != base.car.id {
        return Err(format!("the changes are for {}, not {}", edit.base, base.car.id));
    }
    let mut car = base.car.clone();
    let mut textures = base.textures.clone();
    specs::apply(&mut car, &edit.fields)?;
    let rows = match (base.rows, edit.rows.is_empty()) {
        (Some((db, row)), false) => {
            let mut db = db.clone();
            specs::gt2_apply(&mut db, row, &edit.rows)?;
            Some(db)
        }
        (Some((db, _)), true) => Some(db.clone()),
        (None, true) => None,
        (None, false) => return Err("row changes for a car that has no rows".to_string()),
    };
    paints::apply(&mut car, &mut textures, &edit.paints)?;
    let notes = {
        let mut sets: Vec<&mut MeshSet> = std::iter::once(&mut car.visual.body).chain(car.visual.night.as_mut()).collect();
        texture::apply(&mut sets, &mut textures, &edit.textures, encode)?
    };
    paints::remove(&mut car, &edit.removed_paints)?;
    Ok(Applied {
        car,
        textures,
        rows,
        notes,
    })
}

#[cfg(test)]
mod tests;
