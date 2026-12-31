//! The pictures of a mod file: a changed picture as a patch (its box and mask) or as changed palette entries,
//! written from a mod folder's pictures and read back into them.

use std::collections::{BTreeMap, BTreeSet};

use super::changes::{HEAD, change_lines};
use super::{Members, text_member};
use crate::Faults;
use crate::edit::Pic;
use crate::manifest::short;
use crate::texture::{self, Patch, Picture, TexOp};

/// A patch that covers this many tenths of its picture is said at Share to be the whole picture.
const WHOLE_TENTHS: usize = 9;
/// The file of a car that says which pictures changed.
pub(crate) const PICTURES: &str = "pictures.txt";

fn mask_name(file: &str) -> String {
    format!("{}.mask.png", file.strip_suffix(".png").unwrap_or(file))
}

/// A patch as its two pictures: the box's texels, and its mask (white where a texel is the player's).
pub(super) fn patch_pngs(p: &Patch) -> Result<(Vec<u8>, Vec<u8>), String> {
    let row = (p.w as usize).div_ceil(8);
    let mut mask = vec![0u8; p.rgba.len()];
    for (k, texel) in mask.chunks_exact_mut(4).enumerate() {
        let (x, y) = (k % p.w as usize, k / p.w as usize);
        if p.mask.get(y * row + x / 8).is_some_and(|b| b & (1 << (x % 8)) != 0) {
            texel.fill(255);
        }
    }
    let box_ = Picture { width: p.w, height: p.h, rgba: p.rgba.clone() };
    let mask = Picture { width: p.w, height: p.h, rgba: mask };
    Ok((texture::png(&box_)?, texture::png(&mask)?))
}

/// The patch two pictures of a mod file are. One that holds a texel outside its mask is refused: a mod file
/// holds the player's texels only.
fn patch_of(texture: u32, group: Option<u16>, (x, y): (u32, u32), texels: &[u8], mask: &[u8]) -> Result<Patch, String> {
    let (t, m) = (texture::read_png(texels)?, texture::read_png(mask)?);
    if (t.width, t.height) != (m.width, m.height) {
        return Err("the picture and its mask are not the same size".into());
    }
    let w = t.width as usize;
    let row = w.div_ceil(8);
    let mut bits = vec![0u8; row * t.height as usize];
    for (k, (texel, on)) in t.rgba.chunks_exact(4).zip(m.rgba.chunks_exact(4)).enumerate() {
        if on[3] != 0 && on[0] != 0 {
            bits[(k / w) * row + (k % w) / 8] |= 1 << ((k % w) % 8);
        } else if texel != [0, 0, 0, 0] {
            return Err("the picture holds more than its mask says was changed".into());
        }
    }
    Ok(Patch { texture, group, x, y, w: t.width, h: t.height, rgba: t.rgba, mask: bits })
}

/// An item's own picture of a file name, and the (palette, index) of each of its texels when it is a palette
/// picture.
pub(super) type Own<'a> = &'a dyn Fn(&str) -> Option<(Picture, Option<Vec<(u16, u8)>>)>;

/// The picture changes `ops` as members, and `pictures.txt` that says what each is. A palette picture whose
/// texels all still follow their palette entries goes as those entries, and no texel of it; any other patch as
/// its two pictures, and when that is nearly the whole picture, `said` gets its file name, for Share to say. A
/// picture of a new size is refused (`own` gives the item's own picture of that name).
pub(super) fn picture_members(
    ops: &[TexOp],
    own: Own<'_>,
    what: &str,
    (out, said): (&mut Members, &mut Vec<String>),
) -> Result<(), String> {
    let mut pictures = String::new();
    for op in ops {
        match op {
            TexOp::Patch(p) => {
                let file = texture::file_name(p.texture, p.group);
                let mine = own(&file);
                let entries = mine.as_ref().and_then(|(pic, keys)| texture::entries(pic, keys.as_deref()?, p));
                if let Some(entries) = entries {
                    pictures.push_str(&format!("entries {file} ="));
                    for (pal, i, c) in entries {
                        pictures.push_str(&format!(" {pal}:{i}:{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]));
                    }
                    pictures.push('\n');
                    continue;
                }
                let changed: usize = p.mask.iter().map(|b| b.count_ones() as usize).sum();
                let nearly_whole =
                    |pic: &Picture| changed * 10 >= pic.width as usize * pic.height as usize * WHOLE_TENTHS;
                if mine.is_some_and(|(pic, _)| nearly_whole(&pic)) {
                    said.push(file.clone());
                }
                let (texels, mask) = patch_pngs(p)?;
                pictures.push_str(&format!("patch {file} = {} {}\n", p.x, p.y));
                out.push((mask_name(&file), mask));
                out.push((file, texels));
            }
            TexOp::Resized(r) => {
                let file = texture::file_name(r.texture, None);
                let size = own(&file).map(|(p, _)| format!(" to {} x {}", p.width, p.height));
                return Err(format!(
                    "{file} has a new size. A mod file can hold only pictures of the {what}'s own size. \
                     Change it back{} to share this mod.",
                    size.unwrap_or_default()
                ));
            }
        }
    }
    if !pictures.is_empty() {
        out.push((PICTURES.to_string(), format!("{HEAD}\n{pictures}").into_bytes()));
    }
    Ok(())
}

/// An item's own picture, read when a patch needs it.
pub(super) type Fresh<'a> = &'a dyn Fn(&Pic) -> Result<Picture, String>;
/// The (palette, index) of each texel of an item's own picture (None: a true-color picture), read when palette
/// entries need it.
pub(super) type Keys<'a> = &'a dyn Fn(&Pic) -> Result<Option<Vec<(u16, u8)>>, String>;

/// What `pictures.txt` says of one picture.
enum PicOp {
    /// Changed texels: the box's left and top.
    Patch((u32, u32)),
    /// Changed palette entries.
    Entries(Vec<texture::Entry>),
}

/// The entries of an `entries` line: `palette:index:rrggbbaa` each.
fn entries_of(items: &[&str]) -> Option<Vec<texture::Entry>> {
    items
        .iter()
        .map(|item| {
            let mut parts = item.split(':');
            let (pal, i, c) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?);
            let plain = c.len() == 8 && c.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            let c = u32::from_str_radix(c, 16).ok().filter(|_| plain && parts.next().is_none())?.to_be_bytes();
            // (a clear color is written as all 0: nothing else of it counts)
            (c[3] != 0 || c == [0; 4]).then_some((pal, i, c))
        })
        .collect()
}

/// The folder pictures of an item that a mod file's `members` stand for, put into `files` (a picture nobody
/// changed is named, left empty and listed in `unchanged`: it is not read): each patch of `pictures.txt` on the
/// item's own picture (`fresh`), each line of palette entries on it through its texels' `keys`. `used` gets the
/// members read.
pub(super) fn picture_files(
    (all, fresh, keys): (&[Pic], Fresh<'_>, Keys<'_>),
    members: &BTreeMap<&str, &[u8]>,
    (at, what): (&str, &str),
    faults: &mut Faults,
    (files, unchanged, used): (&mut BTreeMap<String, Vec<u8>>, &mut BTreeSet<String>, &mut BTreeSet<String>),
) {
    let no_fit = |why: String| {
        format!("the changes do not fit the installed {what} ({why}). Get the mod file again, or ask its maker.")
    };
    let mut ops: BTreeMap<&str, PicOp> = BTreeMap::new();
    used.insert(PICTURES.to_string());
    if let Some(lines) = text_member(members, PICTURES, at, faults) {
        let file = format!("{at}{PICTURES}");
        match change_lines(lines) {
            Err(why) => faults.error(&file, no_fit(why)),
            Ok(lines) => {
                for line in lines.filter(|l| !l.trim().is_empty()) {
                    // (a picture of a new size is no line of this file: a mod file holds patches only)
                    let place = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
                        ["patch", name, "=", x, y] => {
                            x.parse().ok().zip(y.parse().ok()).map(|at| (*name, PicOp::Patch(at)))
                        }
                        ["entries", name, "=", items @ ..] if !items.is_empty() => {
                            entries_of(items).map(|e| (*name, PicOp::Entries(e)))
                        }
                        _ => None,
                    };
                    match place.filter(|(name, _)| all.iter().any(|p| p.file == *name)) {
                        None => faults.error(
                            &file,
                            no_fit(format!("'{}' names no changed picture of this {what}", short(line))),
                        ),
                        Some((name, at)) => {
                            if ops.insert(name, at).is_some() {
                                faults.error(&file, no_fit(format!("{} is changed twice", short(name))));
                            }
                        }
                    }
                }
            }
        }
    }
    for p in all {
        let file = format!("{at}{}", p.file);
        let bytes = match ops.get(p.file.as_str()) {
            None => {
                unchanged.insert(p.file.clone());
                Vec::new()
            }
            Some(PicOp::Entries(entries)) => {
                let keyed = keys(p).and_then(|k| k.ok_or_else(|| "the picture has no palette".to_string()));
                let made = keyed.and_then(|k| {
                    texture::png(&texture::with_entries(&fresh(p)?, &k, entries)?)
                });
                match made {
                    Ok(png) => png,
                    Err(why) => {
                        faults.error(&file, no_fit(why));
                        continue;
                    }
                }
            }
            Some(PicOp::Patch(place)) => {
                used.insert(p.file.clone());
                used.insert(mask_name(&p.file));
                let Some(texels) = members.get(p.file.as_str()) else {
                    faults.error(&file, no_fit("the picture is not in the mod file".into()));
                    continue;
                };
                let mask = mask_name(&p.file);
                let mask_bytes =
                    members.get(mask.as_str()).ok_or_else(|| "its mask is not in the mod file".to_string());
                let made = mask_bytes.and_then(|m| {
                    let patch = patch_of(p.texture, p.group, *place, texels, m)?;
                    let fresh = fresh(p)?;
                    texture::png(&texture::patched(&fresh, &patch)?)
                });
                match made {
                    Ok(png) => png,
                    Err(why) => {
                        faults.error(&file, no_fit(why));
                        continue;
                    }
                }
            }
        };
        files.insert(p.file.clone(), bytes);
    }
}
