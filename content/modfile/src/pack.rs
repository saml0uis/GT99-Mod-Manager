//! The mod file (`<tag>.gtmod`): a mod to hand to another player. It holds only what the player changed, and is
//! put on the other player's own installed game.
//!
//! ```text
//! <tag>.gtmod                              a zip ([`crate::zip`])
//!   mod.txt                                as the folder's, without its file lines
//!   cars/<base id>/specs.txt               the changed values of specs.txt
//!   cars/<base id>/paints.txt              the changed values of paints.txt
//!   cars/<base id>/pictures.txt            which pictures changed
//!   cars/<base id>/textures/t00.p00.png       a picture's changed texels (a box; every other texel in it is 0)
//!   cars/<base id>/textures/t00.p00.mask.png  which texels of the box those are
//! ```
//!
//! A changed-lines file starts with `gtl-changes 3`, then a line for each line whose value is another one than
//! in a fresh export. Only the player's own values are in it: no comment, and of a list only the items that
//! changed.
//!
//! ```text
//! val chassis.mass = 1400                  the value of a line with one value
//! items palette.0.3 = = = ff8000ff = =     a list: `=` is the item the car has at this place
//! items car.spec.gearbox.ratios = =0 =1 1.5 =2   a list of another length: `=k` is the car's item k, from 0
//! set paint.7.from = 0                     a line the export does not have (a new paint; a field the game left unset)
//! drop paint.3.name                        the line is gone (a removed paint)
//! ```
//!
//! The lines of a new paint are read against the paint it copies, so a changed palette of it is `items` too.
//!
//! `pictures.txt`: `patch textures/t00.p00.png = 12 40` (the box's left and top), or, for a palette picture whose
//! texels all still follow their palette entries (a recolor, a tint), `entries textures/t00.p00.png = 0:3:ff8000ff`
//! (palette, index, the new color, for each changed entry) and no picture at all: the pattern is the game's and
//! stays on the other player's disc. A picture of a new size is not put into a mod file (Share says so): it would
//! be the game's picture scaled, with the change on it.
//!
//! `gtl-changes 2` files (the version before the `entries` line) are read by the same code.
//!
//! Reading builds the folder's files again in memory from a fresh export of the installed car and these changes,
//! and hands them to [`diff_car`]: a mod file passes every check a folder does, by the same code.

use std::collections::BTreeMap;
use std::path::Path;

use crate::edit::{CarBase, Edit, diff_car};
use crate::manifest::{self, ItemKind, Manifest};
use crate::texture::Encode;
use crate::track::{TrackBase, TrackEdit, diff_track};
use crate::{Faults, folder, names, paints, specs, track, zip};

mod changes;
mod of_car;
mod of_track;
mod pictures;
mod proof;

pub(crate) use changes::{Kind, changed, changes};
pub use of_car::car_members;
pub(crate) use of_car::car_files;
pub use of_track::track_members;
pub(crate) use of_track::track_files;
pub(crate) use pictures::PICTURES;
pub use proof::{found_of_base, found_of_track, text_found_of_base, text_found_of_track};

/// A mod file's ending.
pub const EXT: &str = "gtmod";
/// The most bytes a mod file may have.
pub(crate) const MAX_PACK: u64 = 256 << 20;

/// What a mod file holds of one item: (path inside the item's folder, bytes).
pub(crate) type Members = Vec<(String, Vec<u8>)>;

fn text_member<'a>(members: &BTreeMap<&str, &'a [u8]>, name: &str, at: &str, faults: &mut Faults) -> Option<&'a str> {
    let bytes = *members.get(name)?;
    let t = std::str::from_utf8(bytes).ok().filter(|_| bytes.len() as u64 <= names::MAX_TEXT);
    if t.is_none() {
        faults.error(&format!("{at}{name}"), "the file is not plain text, or too large. Get the mod file again.");
    }
    t
}

/// A mod file as read: its `mod.txt` and its members.
#[derive(Clone, Debug, Default)]
pub struct Pack {
    /// Its `mod.txt`.
    pub manifest: Manifest,
    members: BTreeMap<String, Vec<u8>>,
}

/// Whether `path` is named as a mod file.
pub fn is_pack(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// The mod file of `cars` (base ID, members as [`car_members`] gave them) of the mod `m`. A car with no member
/// is left out, with its lines of `mod.txt`.
#[cfg(test)]
pub(crate) fn write(m: &Manifest, cars: &[(String, Members)]) -> Result<Vec<u8>, String> {
    let items: Vec<(ItemKind, String, Members)> = cars.iter().map(|(id, members)| (ItemKind::Car, id.clone(), members.clone())).collect();
    write_items(m, &items)
}

/// The mod file of `items` (what each is, its base ID, its members as [`car_members`] or [`track_members`] gave
/// them) of the mod `m`. An item with no member is left out, with its lines of `mod.txt`.
pub fn write_items(m: &Manifest, items: &[(ItemKind, String, Members)]) -> Result<Vec<u8>, String> {
    let mut m = m.clone();
    m.files.clear();
    let has = |id: &str| items.iter().any(|c| c.1 == id && !c.2.is_empty());
    m.items.retain(|i| has(&i.1));
    m.bases.retain(|b| has(&b.0));
    if m.items.is_empty() {
        return Err(folder::NOTHING_CHANGED.to_string());
    }
    let mut files = vec![(manifest::FILE.to_string(), m.print().into_bytes())];
    for (kind, id, members) in items {
        for (name, bytes) in members {
            files.push((format!("{}/{name}", kind.folder(id)), bytes.clone()));
        }
    }
    zip::write(&files)
}

/// Probe the central directory without extracting large native payloads.
pub fn has_json_manifest(path: &std::path::Path) -> Result<bool,String> {
    let mut file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let len=file.metadata().map_err(|e|e.to_string())?.len();
    Ok(zip::member(&mut file,len,"manifest.json",256<<10)?.is_some())
}

/// Only after checking the complete distribution against a trusted digest.
/// The native mod and event readers retain their separate limits.
pub fn reviewed_members(bytes:&[u8])->Result<BTreeMap<String,Vec<u8>>,String>{
    if bytes.len()>12<<20{return Err("Oversize package".into())}
    zip::read(bytes,12,20<<20)
}

/// Read a small opt-in event archive in memory. V1's manifest and installer stay separate.
pub fn event_members(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    const LIMIT: usize = 256 * 1024;
    if bytes.len() > LIMIT {
        return Err("event pack exceeds 256 KiB".into());
    }
    zip::read(bytes, 4, LIMIT as u64)
}

/// A mod file's bytes as a [`Pack`]. Problems are listed; with an error among them it is not to be used.
pub fn parse(bytes: &[u8]) -> (Pack, Faults) {
    let mut faults = Faults::default();
    let members = match zip::read(bytes, names::MAX_FILES, folder::MAX_READ) {
        Ok(m) => m,
        Err(why) => {
            faults.error(manifest::FILE, why);
            return (Pack::default(), faults);
        }
    };
    let text = members.get(manifest::FILE).filter(|b| b.len() as u64 <= names::MAX_TEXT).and_then(|b| std::str::from_utf8(b).ok());
    let Some(text) = text else {
        faults.error(manifest::FILE, "this is not a mod file: it has no mod.txt that can be read.");
        return (Pack::default(), faults);
    };
    let (manifest, f) = Manifest::parse(text);
    faults.0.extend(f.0);
    // Every other member is a changes file or a picture of one of the mod's cars.
    let mut others = 0usize;
    for name in members.keys().filter(|n| *n != manifest::FILE) {
        let of_car = manifest.items.iter().any(|(k, id)| {
            let rel = name.strip_prefix(&format!("{}/", k.folder(id)));
            let texts: &[&str] = match k {
                ItemKind::Car => &[specs::FILE, paints::FILE, PICTURES],
                ItemKind::Track => &[track::FILE, PICTURES],
            };
            rel.is_some_and(|r| {
                texts.contains(&r)
                    || r.strip_prefix("textures/").is_some_and(|p| !p.contains('/') && p.ends_with(".png"))
            })
        });
        others += usize::from(!of_car);
        if !of_car && others <= 5 {
            faults.error(name, "not part of a mod file. Get the mod file again.");
        }
    }
    (Pack { manifest, members }, faults)
}

/// The mod file at `path`. A file that is none, or over [`MAX_PACK`], is a fault and never read.
pub fn open(path: &Path) -> (Pack, Faults) {
    let fail = |why: &str| {
        let mut f = Faults::default();
        f.error(manifest::FILE, why);
        (Pack::default(), f)
    };
    match std::fs::symlink_metadata(path) {
        Ok(m) if !m.is_file() => fail("this is not a mod file."),
        Ok(m) if m.len() > MAX_PACK => fail(&format!("the mod file is over {} MB.", MAX_PACK >> 20)),
        Ok(_) => match std::fs::read(path) {
            Ok(bytes) => parse(&bytes),
            Err(e) => fail(&format!("the mod file cannot be read ({e}).")),
        },
        Err(_) => fail("the mod file is not there."),
    }
}

/// The `mod.txt` of the mod file at `path`, read without unpacking anything else (the page shows a mod's name
/// and game before anything is asked of it).
pub fn manifest(path: &Path) -> (Manifest, Faults) {
    let fail = |why: String| {
        let mut f = Faults::default();
        f.error(manifest::FILE, why);
        (Manifest::default(), f)
    };
    let opened = std::fs::symlink_metadata(path).ok().filter(|m| m.is_file()).and_then(|m| Some((std::fs::File::open(path).ok()?, m.len())));
    let Some((mut file, len)) = opened else { return fail("this is not a mod file.".into()) };
    match zip::member(&mut file, len, manifest::FILE, names::MAX_TEXT) {
        Ok(Some(bytes)) => match std::str::from_utf8(&bytes) {
            Ok(text) => Manifest::parse(text),
            Err(_) => fail("this is not a mod file: it has no mod.txt that can be read.".into()),
        },
        Ok(None) => fail("this is not a mod file: it has no mod.txt that can be read.".into()),
        Err(why) => fail(why),
    }
}

/// What the mod file changes on car `base`, as [`folder::read_car`] says it of a folder.
pub fn read_car(pack: &Pack, base: &CarBase<'_>, encode: Encode<'_>, faults: &mut Faults) -> Edit {
    let id = base.car.id.as_str();
    let at = format!("{}/", ItemKind::Car.folder(id));
    let empty = Edit { base: id.to_string(), ..Edit::default() };
    // (whoever reads this has the mod file only: nothing to export again, no changes to redo)
    let advice = format!("It needs the same release of {}. Ask its maker.", manifest::game_name(&pack.manifest.game));
    if !folder::same_base(&pack.manifest, base, &advice, faults) {
        return empty;
    }
    let members: BTreeMap<&str, &[u8]> =
        pack.members.iter().filter_map(|(n, b)| Some((n.strip_prefix(&at)?, b.as_slice()))).collect();
    let Some((files, unchanged)) = car_files(base, &members, &at, faults) else { return empty };
    // The files were built here from a few changed lines: a line number of theirs is in no file the player has.
    let mut own = Faults::default();
    let edit = diff_car(base, &files, &unchanged, &at, encode, &mut own);
    faults.0.extend(own.0.into_iter().map(without_line));
    edit
}

/// What the mod file changes on track `base`, as [`folder::read_track`] says it of a folder.
pub fn read_track(pack: &Pack, base: &TrackBase<'_>, encode: Encode<'_>, faults: &mut Faults) -> TrackEdit {
    let id = base.course.id.as_str();
    let at = format!("{}/", ItemKind::Track.folder(id));
    let empty = TrackEdit { base: id.to_string(), ..TrackEdit::default() };
    let advice = format!("It needs the same release of {}. Ask its maker.", manifest::game_name(&pack.manifest.game));
    if !folder::same_track(&pack.manifest, base, &advice, faults) {
        return empty;
    }
    let members: BTreeMap<&str, &[u8]> =
        pack.members.iter().filter_map(|(n, b)| Some((n.strip_prefix(&at)?, b.as_slice()))).collect();
    let Some((files, unchanged)) = track_files(base, &members, &at, faults) else { return empty };
    let mut own = Faults::default();
    let edit = diff_track(base, &files, &unchanged, &at, encode, &mut own);
    faults.0.extend(own.0.into_iter().map(without_line));
    edit
}

/// A fault without the number of its line: the files of a mod file are built in memory from a few changed
/// lines, so a line number of theirs is in no file the player has.
fn without_line(mut f: crate::Fault) -> crate::Fault {
    if let Some(rest) = f.text.strip_prefix("line ")
        && let Some((no, rest)) = rest.split_once(": ")
        && no.parse::<usize>().is_ok()
    {
        f.text = rest.to_string();
    }
    f
}

/// Where the check of the mod file `path` is written: `<its name>.check.txt` beside it.
pub fn check_name(path: &Path) -> String {
    let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{stem}.check.txt")
}

#[cfg(test)]
mod tests;
