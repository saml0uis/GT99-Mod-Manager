//! The search that shows a mod file holds none of the game's own data: how many runs of a base item's stored
//! bytes and how much of its exported text the members hold.

use std::collections::{BTreeMap, BTreeSet};

use super::of_car::{fresh_texts, new_paint_lines};
use crate::edit::{self, CarBase};
use crate::text::Lines;
use crate::track::{self, TrackBase};
use crate::{paints, specs, texture};

const RUN: usize = 16;

fn telling(w: &[u8]) -> bool {
    let mut seen = [false; 256];
    w.iter().filter(|b| !std::mem::replace(&mut seen[usize::from(**b)], true)).count() >= 6
}

fn mark(w: &[u8]) -> u64 {
    w.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// The proof's search: how many runs of the base car's own data `members` (name, bytes) hold. The data: the car
/// record and the texture record as stored (meshes, indices, palettes, packed blocks) and every picture as
/// decoded texels. A run is 16 bytes with at least 6 different values (a flat color or a row of zeros says nothing),
/// taken every 16 bytes, so any 31 bytes of the base in a row are found, wherever they start. The members are
/// searched as they are (of a line file, the values) and, the pictures among them, as decoded texels.
pub fn found_of_base(base: &CarBase<'_>, members: &[(String, Vec<u8>)]) -> Result<usize, String> {
    use ovol::format::codec::encode_blocks;
    let mut data = vec![encode_blocks(base.car).map_err(|e| e.0)?, encode_blocks(base.textures).map_err(|e| e.0)?];
    for p in edit::pictures(base.car, base.textures) {
        data.push(edit::picture(base.car, base.textures, &p)?.rgba);
    }
    Ok(found_in(&data, members))
}

/// [`found_of_base`] for a track: its head, its textures and its cells as stored, and every picture as decoded
/// texels.
pub fn found_of_track(base: &TrackBase<'_>, members: &[(String, Vec<u8>)]) -> Result<usize, String> {
    use ovol::format::codec::encode_blocks;
    let mut data = vec![encode_blocks(base.course).map_err(|e| e.0)?, encode_blocks(base.textures).map_err(|e| e.0)?];
    for c in base.cells {
        data.push(encode_blocks(c).map_err(|e| e.0)?);
    }
    let (set, all) = track::pictures(base);
    for p in &all {
        data.push(edit::picture_of(&[&set], base.textures, p)?.rgba);
    }
    Ok(found_in(&data, members))
}

fn found_in(data: &[Vec<u8>], members: &[(String, Vec<u8>)]) -> usize {
    let runs: std::collections::HashSet<u64> =
        data.iter().flat_map(|d| d.chunks_exact(RUN)).filter(|w| telling(w)).map(mark).collect();
    let mut found = 0;
    for (name, bytes) in members {
        let decoded = name.ends_with(".png").then(|| texture::read_png(bytes).ok()).flatten().map(|p| p.rgba);
        // (of a line file the values are searched: a line's name is the record's own field name, which the
        // stored record spells too, and is this format's own, not the title's)
        let as_text = name.ends_with(".txt").then(|| std::str::from_utf8(bytes).ok()).flatten();
        let values: Option<Vec<u8>> = as_text.map(|t| {
            t.lines().map(|l| l.split_once('=').map_or(l, |x| x.1)).collect::<Vec<_>>().join("\n").into_bytes()
        });
        for hay in std::iter::once(values.as_ref().unwrap_or(bytes)).chain(decoded.as_ref()) {
            found += hay.windows(RUN).filter(|w| telling(w) && runs.contains(&mark(w))).count();
        }
    }
    found
}

/// The proof's search of the text members: how many of the base car's own values `members` hold as text. A
/// value counts when a line of a member spells out an item the car's line of that name has (a mod file names such
/// an item by its place), and when three items in a row, not all the same, are three in a row of any line of
/// the car. Text lines (names) are not searched. The car's lines are those of a fresh export, with the new paints
/// the members add.
pub fn text_found_of_base(base: &CarBase<'_>, members: &[(String, Vec<u8>)]) -> Result<usize, String> {
    let member = |name: &str| members.iter().find(|m| m.0 == name).and_then(|m| std::str::from_utf8(&m.1).ok());
    let adds = member(paints::FILE).map(new_paint_lines).unwrap_or_default();
    let (car, textures) = paints::with_new(base.car, base.textures, &paints::new_paints(base.car, &adds))?;
    let fresh = fresh_texts(base, &car, &textures)?;
    let kinds: [&dyn Fn(&str) -> bool; 2] = [&specs::text_line, &paints::text_line];
    let per_file = fresh.iter().zip(kinds);
    Ok(per_file.map(|((name, fresh), text)| member(name).map_or(0, |mine| text_found(fresh, mine, text))).sum())
}

/// [`text_found_of_base`] for a track's `track.txt`.
pub fn text_found_of_track(base: &TrackBase<'_>, members: &[(String, Vec<u8>)]) -> usize {
    let mine = members.iter().find(|m| m.0 == track::FILE).and_then(|m| std::str::from_utf8(&m.1).ok());
    mine.map_or(0, |mine| text_found(&track::export_text(base.course), mine, &track::text_line))
}

/// How many values of the line file `fresh` the text `mine` (a line file, or a changed-lines file of it) spells
/// out.
fn text_found(fresh: &str, mine: &str, text: &dyn Fn(&str) -> bool) -> usize {
    let lines = Lines::parse(fresh);
    let own: BTreeMap<&str, Vec<&str>> =
        lines
            .lines
            .iter()
            .filter(|l| !text(&l.name))
            .map(|l| (l.name.as_str(), crate::text::plain(&l.rest).split_whitespace().collect()))
            .collect();
    let runs: BTreeSet<&[&str]> =
        own.values().flat_map(|items| items.windows(3)).filter(|w| w[0] != w[1] || w[1] != w[2]).collect();
    let mut found = 0;
    for line in mine.lines() {
        let Some((name, rest)) = line.split_once('=') else { continue };
        let name = name.trim().rsplit(' ').next().unwrap_or("");
        if text(name) {
            continue;
        }
        let items: Vec<&str> = crate::text::plain(rest).split_whitespace().collect();
        found += items.iter().filter(|t| !t.starts_with('=') && own.get(name).is_some_and(|o| o.contains(*t))).count();
        found += items.windows(3).filter(|w| w.iter().all(|t| !t.starts_with('=')) && runs.contains(w)).count();
    }
    found
}
