//! A track in a mod file: its members from a mod folder's files, and those files built again from the members.

use std::collections::{BTreeMap, BTreeSet};

use super::pictures::{picture_files, picture_members};
use super::{Kind, Members, changed, changes, text_member};
use crate::Faults;
use crate::folder::CarFiles;
use crate::edit::{self, Pic};
use crate::texture::Encode;
use crate::track::{self, TrackBase, diff_track};

/// What a mod file holds of one track: the changed values of `track.txt` and the changed texels of its pictures,
/// as [`car_members`] gives a car's. The folder must pass Check first.
pub fn track_members(
    base: &TrackBase<'_>,
    (files, unchanged): &CarFiles,
    encode: Encode<'_>,
) -> Result<(Members, Vec<String>), String> {
    let mut faults = Faults::default();
    let edit = diff_track(base, files, unchanged, "", encode, &mut faults);
    if let Some(f) = faults.0.iter().find(|f| f.level == crate::Level::Error) {
        return Err(f.to_string());
    }
    let mut out = Vec::new();
    let now = files
        .get(track::FILE)
        .and_then(|b| std::str::from_utf8(b).ok())
        .ok_or_else(|| format!("{} cannot be read", track::FILE))?;
    let kind = Kind { text: &track::text_line, optional: &|_| false };
    let lines = changes(&track::export_text(base.course), now.strip_prefix('\u{feff}').unwrap_or(now), kind)?;
    if !unchanged.contains(track::FILE) && !lines.is_empty() {
        out.push((track::FILE.to_string(), lines.into_bytes()));
    }
    let (set, all) = track::pictures(base);
    let own = |file: &str| {
        let p = all.iter().find(|p| p.file == file)?;
        Some((edit::picture_of(&[&set], base.textures, p).ok()?, edit::keys_of(&[&set], base.textures, p).ok()?))
    };
    let mut said = Vec::new();
    picture_members(&edit.textures, &own, "track", (&mut out, &mut said))?;
    out.sort();
    // What was written is read back here: a mod file gives the changes the folder gives, or it is not written.
    let members: BTreeMap<&str, &[u8]> = out.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let mut faults = Faults::default();
    let back = track_files(base, &members, "", &mut faults)
        .map(|(f, u)| diff_track(base, &f, &u, "", encode, &mut faults));
    match (back, faults.0.iter().find(|f| f.level == crate::Level::Error)) {
        (Some(back), None) if back == edit => Ok((out, said)),
        (_, Some(f)) => Err(format!("this mod cannot be put into a mod file yet ({f})")),
        _ => Err("this mod cannot be put into a mod file yet (its changes do not read back the same)".into()),
    }
}

/// The folder files of track `base` that a mod file's `members` of it stand for, as [`car_files`] gives a car's.
pub(crate) fn track_files(
    base: &TrackBase<'_>,
    members: &BTreeMap<&str, &[u8]>,
    at: &str,
    faults: &mut Faults,
) -> Option<CarFiles> {
    let before = faults.errors();
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut unchanged: BTreeSet<String> = BTreeSet::new();
    let mut used: BTreeSet<String> = BTreeSet::from([track::FILE.to_string()]);
    let fresh = track::export_text(base.course);
    let now = match text_member(members, track::FILE, at, faults) {
        Some(lines) => match changed(&fresh, lines, &track::text_line) {
            Ok(t) => t,
            Err(why) => {
                let why = format!(
                    "the changes do not fit the installed track ({why}). Get the mod file again, or ask its maker."
                );
                faults.error(&format!("{at}{}", track::FILE), why);
                return None;
            }
        },
        None => {
            unchanged.insert(track::FILE.to_string());
            fresh
        }
    };
    if faults.errors() > before {
        return None;
    }
    files.insert(track::FILE.to_string(), now.into_bytes());
    let (set, all) = track::pictures(base);
    let own = |p: &Pic| edit::picture_of(&[&set], base.textures, p);
    let keys = |p: &Pic| edit::keys_of(&[&set], base.textures, p);
    picture_files((&all, &own, &keys), members, (at, "track"), faults, (&mut files, &mut unchanged, &mut used));
    for name in members.keys().filter(|n| !used.contains(**n)) {
        faults.error(&format!("{at}{name}"), "not part of this track's changes. Get the mod file again.");
    }
    (faults.errors() == before).then_some((files, unchanged))
}
