//! A car in a mod file: its members from a mod folder's files, and those files built again from the members.

use std::collections::{BTreeMap, BTreeSet};

use ovol::models::records::car::Car;
use ovol::models::records::texture::TexSet;

use super::pictures::{picture_files, picture_members};
use super::{Kind, Members, changed, changes, text_member};
use crate::edit::{self, CarBase, Pic, diff_car};
use crate::folder::CarFiles;
use crate::texture::Encode;
use crate::{Faults, paints, specs};

/// The car with the new paints of its `paints.txt` (its other lines and its pictures are read against it).
fn with_new_paints(base: &CarBase<'_>, paints_text: &str) -> Result<(Car, TexSet), String> {
    paints::with_new(base.car, base.textures, &paints::new_paints(base.car, paints_text))
}

/// The two line files of a car as a fresh export writes them, `paints.txt` of the car `painted` (the base with
/// the mod's new paints), and what kind of lines each has.
pub(super) fn fresh_texts(
    base: &CarBase<'_>,
    painted: &Car,
    textures: &TexSet,
) -> Result<[(&'static str, String); 2], String> {
    Ok([(specs::FILE, edit::specs_text(base)?), (paints::FILE, paints::export(painted, textures))])
}

/// What a mod file holds of one car: its members (path inside the car's folder, bytes), from the car's files in
/// a mod folder ([`folder::car_files`]). Only what the player changed goes in; nothing when nothing was. The
/// folder must pass Check first. A picture of a new size is refused: it is the game's own picture scaled, most
/// of the time, and a mod file holds nothing of the game. With the members: the pictures that go in nearly
/// whole (a true-color picture tinted, a picture painted over), for Share to say.
pub fn car_members(
    base: &CarBase<'_>,
    (files, unchanged): &CarFiles,
    encode: Encode<'_>,
) -> Result<(Members, Vec<String>), String> {
    let mut faults = Faults::default();
    let edit = diff_car(base, files, unchanged, "", encode, &mut faults);
    if let Some(f) = faults.0.iter().find(|f| f.level == crate::Level::Error) {
        return Err(f.to_string());
    }
    let mut out = Vec::new();
    let text_of = |name: &str| {
        let t = files
            .get(name)
            .and_then(|b| std::str::from_utf8(b).ok())
            .ok_or_else(|| format!("{name} cannot be read"))?;
        Ok::<&str, String>(t.strip_prefix('\u{feff}').unwrap_or(t))
    };
    let (painted, textures) = with_new_paints(base, text_of(paints::FILE)?)?;
    let stock = paints::line_names(base.car, base.textures);
    let never = |_: &str| false;
    let new_paint = |name: &str| !stock.contains(name);
    let kinds = [
        Kind { text: &specs::text_line, optional: &never },
        Kind { text: &paints::text_line, optional: &new_paint },
    ];
    for ((name, fresh), kind) in fresh_texts(base, &painted, &textures)?.iter().zip(kinds) {
        let lines = changes(fresh, text_of(name)?, kind)?;
        if !unchanged.contains(*name) && !lines.is_empty() {
            out.push((name.to_string(), lines.into_bytes()));
        }
    }
    // (the pictures are read against the car with the mod's new paints, as the reader does)
    let own = |file: &str| {
        let p = edit::pictures(&painted, &textures).into_iter().find(|p| p.file == file)?;
        Some((edit::picture(&painted, &textures, &p).ok()?, edit::keys(&painted, &textures, &p).ok()?))
    };
    let mut said = Vec::new();
    picture_members(&edit.textures, &own, "car", (&mut out, &mut said))?;
    out.sort();
    // What was written is read back here: a mod file gives the changes the folder gives, or it is not written.
    let members: BTreeMap<&str, &[u8]> = out.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let mut faults = Faults::default();
    let back = car_files(base, &members, "", &mut faults).map(|(f, u)| diff_car(base, &f, &u, "", encode, &mut faults));
    match (back, faults.0.iter().find(|f| f.level == crate::Level::Error)) {
        (Some(back), None) if back == edit => Ok((out, said)),
        (_, Some(f)) => Err(format!("this mod cannot be put into a mod file yet ({f})")),
        _ => Err("this mod cannot be put into a mod file yet (its changes do not read back the same)".into()),
    }
}

/// The new paints a `paints.txt` member adds, as the lines `paint.N.from = <paint>` of a file of their own (the
/// member's other lines are read against the car with these paints).
pub(super) fn new_paint_lines(changes: &str) -> String {
    let mut out = String::from("new paints\n");
    let from_lines = changes.lines().filter_map(|l| l.strip_prefix("set paint.")).filter(|l| l.contains(".from ="));
    for line in from_lines.take(paints::MAX_PAINTS + 1) {
        out.push_str(&format!("paint.{line}\n"));
    }
    out
}

/// The folder files of car `base` that a mod file's `members` of it stand for: a fresh export with the changes
/// on it, as [`diff_car`] takes them (a picture nobody changed is named and left empty: it is not read). `at` is
/// the car's folder, for the fault lines. None, with the reason in `faults`, when the members do not fit the car.
pub(crate) fn car_files(
    base: &CarBase<'_>,
    members: &BTreeMap<&str, &[u8]>,
    at: &str,
    faults: &mut Faults,
) -> Option<CarFiles> {
    let before = faults.errors();
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut unchanged: BTreeSet<String> = BTreeSet::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let no_fit = |why: String| {
        format!("the changes do not fit the installed car ({why}). Get the mod file again, or ask its maker.")
    };
    // The car with the mod's new paints first: every other line of paints.txt, and the pictures, are its.
    let adds = text_member(members, paints::FILE, at, faults).map(new_paint_lines).unwrap_or_default();
    let painted = paints::with_new(base.car, base.textures, &paints::new_paints(base.car, &adds));
    let fresh = painted.and_then(|(car, textures)| Ok((fresh_texts(base, &car, &textures)?, car, textures)));
    let (fresh, car, textures) = match fresh {
        Ok(f) => f,
        Err(why) if faults.errors() == before => {
            faults.error(
                &format!("{at}{}", specs::FILE),
                format!("the installed car cannot be read ({why}). Install the game again."),
            );
            return None;
        }
        Err(_) => return None,
    };
    let kinds: [&dyn Fn(&str) -> bool; 2] = [&specs::text_line, &paints::text_line];
    for ((name, fresh), text) in fresh.into_iter().zip(kinds) {
        used.insert(name.to_string());
        let now = match text_member(members, name, at, faults) {
            Some(lines) => match changed(&fresh, lines, text) {
                Ok(t) => t,
                Err(why) => {
                    faults.error(&format!("{at}{name}"), no_fit(why));
                    continue;
                }
            },
            None => {
                unchanged.insert(name.to_string());
                fresh
            }
        };
        files.insert(name.to_string(), now.into_bytes());
    }
    if faults.errors() > before {
        return None;
    }
    let all = edit::pictures(&car, &textures);
    let fresh = |p: &Pic| edit::picture(&car, &textures, p);
    let keys = |p: &Pic| edit::keys(&car, &textures, p);
    picture_files((&all, &fresh, &keys), members, (at, "car"), faults, (&mut files, &mut unchanged, &mut used));
    for name in members.keys().filter(|n| !used.contains(**n)) {
        faults.error(&format!("{at}{name}"), "not part of this car's changes. Get the mod file again.");
    }
    (faults.errors() == before).then_some((files, unchanged))
}
