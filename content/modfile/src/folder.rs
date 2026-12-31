//! A mod folder on disk: Export writes an item into it, Check reads it back as Edits.
//!
//! This is the half that knows files but no install: whoever has the base records (the installer) hands them in
//! as a [`CarBase`] with the base's identity, and gets files written or an [`Edit`] back. Reading follows the
//! rules of [`names`]: no path out of the folder, no link, sizes checked first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ovol::format::codec::encode_blocks;

use crate::edit::{CarBase, Edit, diff_car, export_car};
use crate::track::{TrackBase, TrackEdit, diff_track, export_track};
use crate::manifest::{self, ItemKind, Manifest, short};
use crate::texture::Encode;
use crate::{Fault, Faults, names, sha_hex};

/// The file Check writes.
pub(crate) const CHECK_FILE: &str = "check.txt";

/// A base car's identity, as `mod.txt` keeps it: (part, 64 hex). A mod made from one version of a car is not
/// put on another.
pub(crate) fn car_identity(base: &CarBase<'_>) -> Result<Vec<(String, String)>, String> {
    let hex = |b: Result<Vec<u8>, ovol::format::Error>| b.map(|b| sha_hex(&b)).map_err(|e| e.0);
    let mut out = vec![
        ("car".to_string(), hex(encode_blocks(base.car))?),
        ("textures".to_string(), hex(encode_blocks(base.textures))?),
    ];
    if let Some((db, row)) = base.rows {
        let slots = crate::specs::gt2_slots(db, row)?;
        // (the values, not the printed file: a reworded comment or a new limit leaves the car the same car)
        out.push(("rows".to_string(), sha_hex(crate::specs::rows_identity(&slots).as_bytes())));
    }
    Ok(out)
}

/// A base track's identity, as `mod.txt` keeps it: its head and its textures (what a track mod changes; the road
/// and the cells are taken from the install when the mod is added).
pub fn track_identity(base: &TrackBase<'_>) -> Result<Vec<(String, String)>, String> {
    let hex = |b: Result<Vec<u8>, ovol::format::Error>| b.map(|b| sha_hex(&b)).map_err(|e| e.0);
    Ok(vec![("course".to_string(), hex(encode_blocks(base.course))?), ("textures".to_string(), hex(encode_blocks(base.textures))?)])
}

/// The manifest of the mod folder `folder` (E1 when there is none).
pub fn manifest(folder: &Path) -> (Manifest, Faults) {
    match names::read_text(folder, manifest::FILE) {
        Ok(text) => Manifest::parse(&text),
        Err(why) => {
            let mut f = Faults::default();
            // (a file that is there and cannot be read says why: only a missing one is no mod)
            match std::fs::symlink_metadata(folder.join(manifest::FILE)) {
                Ok(_) => f.0.push(why),
                Err(_) => f.error(manifest::FILE, "this folder is not a mod. Export a car or track first."),
            }
            (Manifest::default(), f)
        }
    }
}

/// The most bytes of one car's files read for a Check (its texts and pictures together).
pub(crate) const MAX_READ: u64 = 512 << 20;

/// Why file `rel` of `folder` cannot be written: a part of its path is a link (a write would leave the folder).
fn link_in(folder: &Path, rel: &str) -> Option<String> {
    let mut at = folder.to_path_buf();
    for part in rel.split('/') {
        at = at.join(part);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Some(format!("{rel}: {part} is a link to another place. Remove the link and put the real files here."));
        }
    }
    None
}

/// Writes file `rel` whole or not at all: under another name beside it, then moved over it. A link anywhere on
/// its path is never written through.
pub fn write(folder: &Path, rel: &str, bytes: &[u8]) -> Result<(), String> {
    let path = names::inside(folder, rel).map_err(|f| f.to_string())?;
    if let Some(why) = link_in(folder, rel) {
        return Err(why);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{rel}: {e}"))?;
    }
    let mut part = path.clone().into_os_string();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let done = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &path));
    done.map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{rel}: {e}")
    })
}

/// The file of the folder an export may not write over, or None: one the player changed since Export wrote it
/// (its hash is not the manifest's, nor the new export's: an export that stopped partway goes on), one that
/// cannot be read (a link, too large: it is not taken for unchanged), or one in the way that the manifest does not
/// list and that is not what would be written.
fn changed(folder: &Path, m: &Manifest, new: &BTreeMap<String, String>) -> Option<String> {
    let there = |path: &str| std::fs::symlink_metadata(names::inside(folder, path).ok()?).ok();
    let differs = |path: &str, hex: Option<&str>| match names::read(folder, path, names::MAX_FILE) {
        Ok(now) => {
            let now = sha_hex(&now);
            hex != Some(now.as_str()) && new.get(path) != Some(&now)
        }
        Err(_) => true,
    };
    let listed = m.files.iter().find(|(path, hex)| there(path).is_some() && differs(path, Some(hex)));
    let unlisted = || new.keys().find(|p| m.file_hash(p).is_none() && there(p).is_some() && differs(p, None));
    listed.map(|f| f.0.clone()).or_else(|| unlisted().cloned()).or_else(|| new.keys().find_map(|p| link_in(folder, p).map(|_| p.clone())))
}

/// A mark for a new mod folder: 16 hex digits no other folder gets.
fn new_id(name: &str, id: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    sha_hex(format!("{name}\n{id}\n{now}\n{}", std::process::id()).as_bytes())[..16].to_string()
}

/// Writes car `base` into the mod folder `folder`: a new mod named `name` for `game`, or one more car of the mod
/// that is there. Returns how many files were written. A folder with files the player changed is not written
/// into.
#[cfg(test)]
pub(crate) fn write_car(
    folder: &Path,
    name: &str,
    game: &str,
    made_with: &str,
    base: &CarBase<'_>,
) -> Result<usize, String> {
    write_car_as(folder, (name, None), game, made_with, base)
}

/// [`write_car`], a new mod with the tag `tag` (None: made from the name and the folder's own mark,
/// [`manifest::tag_of`]).
pub fn write_car_as(
    folder: &Path,
    (name, tag): (&str, Option<&str>),
    game: &str,
    made_with: &str,
    base: &CarBase<'_>,
) -> Result<usize, String> {
    let item = Item { kind: ItemKind::Car, id: base.car.id.as_str(), files: export_car(base)?, identity: car_identity(base)? };
    write_item(folder, (name, tag), game, made_with, item)
}

/// Writes track `base` into the mod folder `folder`, as [`write_car`] does a car.
pub fn write_track(folder: &Path, name: &str, game: &str, made_with: &str, base: &TrackBase<'_>) -> Result<usize, String> {
    let item = Item { kind: ItemKind::Track, id: base.course.id.as_str(), files: export_track(base)?, identity: track_identity(base)? };
    write_item(folder, (name, None), game, made_with, item)
}

/// An item as Export writes it: its files (path inside its folder, bytes) and its base's identity parts.
struct Item<'a> {
    kind: ItemKind,
    id: &'a str,
    files: Vec<(String, Vec<u8>)>,
    identity: Vec<(String, String)>,
}

fn write_item(folder: &Path, (name, tag): (&str, Option<&str>), game: &str, made_with: &str, item: Item<'_>) -> Result<usize, String> {
    let Item { kind, id, files, identity } = item;
    let word = kind.word();
    if id.contains('~') {
        return Err(format!("This {word} belongs to a mod. Cars and tracks of mods cannot be exported yet."));
    }
    if manifest::game_of(id) != Some(game) || !manifest::id_ok(id) {
        return Err(format!("{} is not a {word} of {}.", short(id), manifest::game_name(game)));
    }
    let at = format!("{}/", kind.folder(id));
    let new: BTreeMap<String, String> = files.iter().map(|(rel, bytes)| (format!("{at}{rel}"), sha_hex(bytes))).collect();
    let is_new = std::fs::symlink_metadata(folder.join(manifest::FILE)).is_err();
    let mut m = if !is_new {
        let (m, faults) = manifest(folder);
        if let Some(f) = faults.0.iter().find(|f| f.level == crate::Level::Error) {
            return Err(f.to_string());
        }
        if m.game != game {
            return Err(format!(
                "This mod is for {}. Make a second mod for a {word} of {}.",
                manifest::game_name(&m.game),
                manifest::game_name(game)
            ));
        }
        if let Some(path) = changed(folder, &m, &new) {
            return Err(format!("The folder has changes ({}). Rename it or choose another.", short(&path)));
        }
        m
    } else {
        if let Some(why) = manifest::name_fault(name) {
            return Err(why);
        }
        if folder.exists() && std::fs::read_dir(folder).map_err(|e| e.to_string())?.next().is_some() {
            return Err("The folder is not empty and is not a mod. Choose another.".to_string());
        }
        // The tag holds the folder's own mark: two players who export the same car get two tags, and their mod
        // files install side by side.
        let folder_id = new_id(name, id);
        Manifest {
            name: name.to_string(),
            tag: tag.map_or_else(|| manifest::tag_of(name, &folder_id), str::to_string),
            game: game.to_string(),
            folder_id,
            ..Manifest::default()
        }
    };
    m.made_with = made_with.to_string();
    // A new mod is written beside its place and moved there whole: a stop partway leaves nothing in the way.
    let part = match (is_new, folder.file_name(), folder.parent()) {
        (true, Some(n), Some(dir)) => {
            let mut name = std::ffi::OsString::from(".");
            name.push(n);
            name.push(".part");
            let part = dir.join(name);
            if std::fs::symlink_metadata(&part).is_ok() {
                std::fs::remove_dir_all(&part).map_err(|e| format!("{}: {e}", part.display()))?;
            }
            Some(part)
        }
        _ => None,
    };
    let target = folder;
    let folder = part.as_deref().unwrap_or(folder);
    m.items.retain(|i| i.1 != id);
    m.items.push((kind, id.to_string()));
    m.bases.retain(|b| b.0 != id);
    m.bases.extend(identity.into_iter().map(|(part, hex)| (id.to_string(), part, hex)));
    m.files.retain(|f| !f.0.starts_with(&at));
    m.files.extend(new.iter().map(|(path, hex)| (path.clone(), hex.clone())));
    m.files.sort();
    let all = files.iter().try_for_each(|(rel, bytes)| write(folder, &format!("{at}{rel}"), bytes));
    let moved = all.and_then(|()| write(folder, manifest::FILE, m.print().as_bytes())).and_then(|()| match &part {
        Some(part) => {
            // (the place may be an empty folder)
            let _ = std::fs::remove_dir(target);
            std::fs::rename(part, target).map_err(|e| format!("{}: {e}", target.display()))
        }
        None => Ok(()),
    });
    if let (Err(_), Some(part)) = (&moved, &part) {
        let _ = std::fs::remove_dir_all(part);
    }
    moved.map(|()| files.len())
}

/// What the player changed on car `base` of the mod `m` in `folder`. Problems go to `faults`; with an error among
/// them the Edit is not to be used. A file whose hash is the manifest's is not parsed.
pub fn read_car(folder: &Path, m: &Manifest, base: &CarBase<'_>, encode: Encode<'_>, faults: &mut Faults) -> Edit {
    let id = base.car.id.as_str();
    let at = format!("{}/", ItemKind::Car.folder(id));
    match car_files(folder, m, base, faults) {
        Some((files, unchanged)) => diff_car(base, &files, &unchanged, &at, encode, faults),
        None => Edit { base: id.to_string(), ..Edit::default() },
    }
}

/// What a folder's owner reads when the installed car is another version than the mod's.
pub(crate) const OTHER_VERSION: &str = "Export it again and redo the changes, or install the same version.";

/// Whether car `base` is the one mod `m` was made from (E3: a fault when it is another version, ending in
/// `advice`: what the one who reads it can do).
pub(crate) fn same_base(m: &Manifest, base: &CarBase<'_>, advice: &str, faults: &mut Faults) -> bool {
    same_identity(m, (ItemKind::Car, base.car.id.as_str()), car_identity(base), advice, faults)
}

/// [`same_base`] for a track.
pub(crate) fn same_track(m: &Manifest, base: &TrackBase<'_>, advice: &str, faults: &mut Faults) -> bool {
    same_identity(m, (ItemKind::Track, base.course.id.as_str()), track_identity(base), advice, faults)
}

fn same_identity(m: &Manifest, (kind, id): (ItemKind, &str), now: Result<Vec<(String, String)>, String>, advice: &str, faults: &mut Faults) -> bool {
    match now {
        Ok(now) => {
            let then: Vec<(&str, &str)> = m.base_parts(id).collect();
            let same = !then.is_empty() && now.iter().all(|(p, h)| then.iter().any(|t| t.0 == p && t.1 == h)) && then.len() == now.len();
            if !same {
                faults.error(manifest::FILE, format!("this mod was made from another version of {}. {advice}", short(id)));
            }
            same
        }
        Err(why) => {
            faults.error(manifest::FILE, format!("{}: the installed {} cannot be read ({why}). Install the game again.", short(id), kind.word()));
            false
        }
    }
}

/// A car's files as [`diff_car`] takes them: path inside the car's folder to bytes, and which are as Export wrote
/// them.
pub(crate) type CarFiles = (BTreeMap<String, Vec<u8>>, BTreeSet<String>);

/// The files of car `base` of the mod `m` in `folder`. None, with the reason in `faults`, when they cannot be used.
pub fn car_files(folder: &Path, m: &Manifest, base: &CarBase<'_>, faults: &mut Faults) -> Option<CarFiles> {
    if !same_base(m, base, OTHER_VERSION, faults) {
        return None;
    }
    item_files(folder, m, (ItemKind::Car, base.car.id.as_str()), &["specs.txt", "paints.txt"], faults)
}

/// The files of track `base` of the mod `m` in `folder`, as [`car_files`] gives a car's.
pub fn track_files(folder: &Path, m: &Manifest, base: &TrackBase<'_>, faults: &mut Faults) -> Option<CarFiles> {
    if !same_track(m, base, OTHER_VERSION, faults) {
        return None;
    }
    item_files(folder, m, (ItemKind::Track, base.course.id.as_str()), &[crate::track::FILE], faults)
}

/// What the player changed on track `base` of the mod `m` in `folder`, as [`read_car`] says it of a car.
pub fn read_track(folder: &Path, m: &Manifest, base: &TrackBase<'_>, encode: Encode<'_>, faults: &mut Faults) -> TrackEdit {
    let id = base.course.id.as_str();
    let at = format!("{}/", ItemKind::Track.folder(id));
    match track_files(folder, m, base, faults) {
        Some((files, unchanged)) => diff_track(base, &files, &unchanged, &at, encode, faults),
        None => TrackEdit { base: id.to_string(), ..TrackEdit::default() },
    }
}

/// The files of item `id` in `folder` that are the mod's own: its line files `texts`, its pictures and what
/// Export listed.
fn item_files(folder: &Path, m: &Manifest, (kind, id): (ItemKind, &str), texts: &[&str], faults: &mut Faults) -> Option<CarFiles> {
    let at = format!("{}/", kind.folder(id));
    let listed = match names::list(folder) {
        Ok(l) => l,
        Err(f) => {
            faults.0.push(f);
            return None;
        }
    };
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut unchanged: BTreeSet<String> = BTreeSet::new();
    let before = faults.errors();
    let mut total = 0u64;
    let mut others = 0usize;
    for path in listed.iter().filter(|p| p.starts_with(&at)) {
        let rel = &path[at.len()..];
        // Only the mod's own files are read: the two texts, the pictures, and what Export listed. What Blender,
        // painting programs and the player leave beside them is named and never opened.
        let text = texts.contains(&rel);
        let picture = rel.strip_prefix("textures/").is_some_and(|n| !n.contains('/') && n.ends_with(".png"));
        if rel == crate::model::CAR_FILE || !(text || picture || m.file_hash(path).is_some()) {
            // (what Blender and painting programs leave is not worth a line)
            let work = [".blend", ".blend1", ".xcf", ".psd", ".kra"].iter().any(|x| rel.ends_with(x));
            others += usize::from(!work);
            if others <= 5 && !work && rel != crate::model::CAR_FILE {
                faults.warning(path, "not used: this file is not part of the mod.");
            }
            continue;
        }
        let size = std::fs::symlink_metadata(names::inside(folder, path).unwrap_or_default()).map_or(0, |m| m.len());
        if total.saturating_add(size) > MAX_READ {
            faults.error(&at, format!("the {}'s files are over {} MB together. Make the pictures smaller.", kind.word(), MAX_READ >> 20));
            return None;
        }
        match names::read(folder, path, if text { names::MAX_TEXT } else { names::MAX_FILE }) {
            Ok(bytes) => {
                total += bytes.len() as u64;
                if m.file_hash(path) == Some(sha_hex(&bytes).as_str()) {
                    unchanged.insert(rel.to_string());
                }
                files.insert(rel.to_string(), bytes);
            }
            Err(f) => faults.0.push(f),
        }
    }
    // E4: a file Export wrote is gone.
    for (path, _) in m.files.iter().filter(|f| f.0.starts_with(&at)) {
        if !files.contains_key(&path[at.len()..]) && !faults.0.iter().any(|f| f.file == *path) {
            faults.0.push(manifest::missing(path));
        }
    }
    if faults.errors() > before {
        return None;
    }
    Some((files, unchanged))
}

/// Writes `check.txt` into the folder: the problems, or "No problems.".
pub fn write_check(folder: &Path, faults: &Faults) -> Result<(), String> {
    write(folder, CHECK_FILE, faults.check_txt().as_bytes())
}

/// The fault of a folder that is still as Export wrote it.
pub const NOTHING_CHANGED: &str = "nothing was changed, so there is nothing to install.";

/// The line a row shows after a check: "No problems." or how many, and where they are listed.
pub fn check_line(folder: &Path, faults: &Faults) -> String {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let errors: Vec<&Fault> = faults.0.iter().filter(|f| f.level == crate::Level::Error).collect();
    if let [only] = errors[..]
        && only.text == NOTHING_CHANGED
    {
        return format!("Nothing is changed yet. Edit the files in MODS/{name}.");
    }
    match faults.errors() {
        0 => "No problems.".to_string(),
        1 => format!("1 problem. See MODS/{name}/{CHECK_FILE}."),
        n => format!("{n} problems. See MODS/{name}/{CHECK_FILE}."),
    }
}

#[cfg(test)]
mod tests;
