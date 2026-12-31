//! A car's or track's pictures as PNG files, and a changed picture back into the records.
//!
//! `textures/t<NN>.png` is texture NN of the item's `TexSet` as 8-bit RGBA. A palette texture (GT1, GT2) is one
//! index image under many palettes, so it gets a picture for each palette group a material uses:
//! `t<NN>.p<PP>.png`, each texel through the palette of the first face whose UV triangle covers it (a GT2 face
//! adds its band to the group's first palette), texels under no face through the group's first palette.
//!
//! A changed picture is kept as a [`Patch`]: one box around the changed texels and a mask of one bit a texel, so
//! only the player's own texels are in it. [`apply`] puts a patch back:
//!
//! * a palette picture whose pattern is the same (every texel that had one index under one band still has one
//!   color): the palette entries change, the indices stay. Nothing is lost;
//! * any other palette picture: a new texture for that group, each band's part cut down to its palette size when
//!   the player painted more colors ([`Merged`] says how many);
//! * a true-color picture: stored again by the encoder the caller passes (the title's own).
//!
//! A texel that is fully clear (alpha 0) before and after is unchanged whatever its color: paint programs do not
//! keep the color of a clear texel.

use std::collections::BTreeMap;

use ovol::models::records::car::MeshSet;
use ovol::models::records::material::Material;
use ovol::models::records::mesh::Indices;
use ovol::models::records::texture::{BcFormat, Pixels, TexRef, TexSet, Texture};

/// The longest side of a picture.
pub(crate) const MAX_SIDE: u32 = 4096;

/// An RGBA picture, 8 bits a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Texels across.
    pub width: u32,
    /// Texels down.
    pub height: u32,
    /// `width * height * 4` bytes, rows from the top.
    pub rgba: Vec<u8>,
}

/// `p` as a PNG file. The same picture gives the same bytes.
pub fn png(p: &Picture) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, p.width, p.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(&p.rgba).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// A PNG file as a picture. Its size is read and checked (1 to [`MAX_SIDE`] a side) before its texels are. The
/// error is a line for a player.
pub fn read_png(bytes: &[u8]) -> Result<Picture, String> {
    let not_png = || "not a PNG picture. Save it as PNG.".to_string();
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut rd = dec.read_info().map_err(|_| not_png())?;
    let (w, h) = (rd.info().width, rd.info().height);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("{w} x {h} is too large. The largest side is {MAX_SIDE}."));
    }
    let size = rd.output_buffer_size().ok_or_else(not_png)?;
    if size > (MAX_SIDE as usize) * (MAX_SIDE as usize) * 4 {
        return Err(not_png());
    }
    let mut buf = vec![0u8; size];
    let info = rd.next_frame(&mut buf).map_err(|_| not_png())?;
    let n = (w as usize) * (h as usize);
    let need = |per: usize| buf.get(..n * per).ok_or_else(not_png);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => need(4)?.to_vec(),
        png::ColorType::Rgb => need(3)?.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Grayscale => need(1)?.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => need(2)?.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Indexed => return Err(not_png()),
    };
    Ok(Picture {
        width: w,
        height: h,
        rgba,
    })
}

/// Texel `at` of an index image.
fn index_at(bits: u8, indices: &[u8], stride: usize, x: usize, y: usize) -> Option<u8> {
    match bits {
        4 => indices.get(y * stride + x / 2).map(|b| if x.is_multiple_of(2) { b & 15 } else { b >> 4 }),
        8 => indices.get(y * stride + x).copied(),
        _ => None,
    }
}

fn stride_of(bits: u8, width: u32) -> usize {
    (width as usize * usize::from(bits)).div_ceil(8)
}

/// A true-color texture's texels (BC blocks decoded, RGBA as stored). None for a palette texture.
pub(crate) fn decode(t: &Texture) -> Result<Option<Picture>, String> {
    let (w, h) = (t.width as usize, t.height as usize);
    if w == 0 || h == 0 || t.width > 16_384 || t.height > 16_384 {
        return Err(format!("texture {}: size {w} x {h}", t.name));
    }
    let rgba = match &t.pixels {
        Pixels::Palette { .. } => return Ok(None),
        Pixels::Rgba8(b) => {
            if b.len() != w * h * 4 {
                return Err(format!("texture {}: {} bytes for {w} x {h}", t.name, b.len()));
            }
            b.clone()
        }
        Pixels::Bc { format, blocks } => {
            let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
            let size = match format {
                BcFormat::Bc1 | BcFormat::Bc4 => 8,
                BcFormat::Bc7 => 16,
            };
            if blocks.len() != bw * bh * size {
                return Err(format!("texture {}: {} block bytes for {w} x {h}", t.name, blocks.len()));
            }
            let mut out = vec![0u8; w * h * 4];
            let mut px = [0u8; 64];
            let mut gray = [0u8; 16];
            for (k, b) in blocks.chunks_exact(size).enumerate() {
                let (bx, by) = (k % bw, k / bw);
                match format {
                    BcFormat::Bc1 => block_compression::decode::decode_block_bc1(b, &mut px, 16),
                    BcFormat::Bc7 => block_compression::decode::decode_block_bc7(b, &mut px, 16),
                    BcFormat::Bc4 => {
                        block_compression::decode::decode_block_bc4(b, &mut gray, 4);
                        for (p, g) in px.chunks_exact_mut(4).zip(gray) {
                            p.copy_from_slice(&[g, g, g, 255]);
                        }
                    }
                }
                for yy in 0..4 {
                    for xx in 0..4 {
                        let (x, y) = (bx * 4 + xx, by * 4 + yy);
                        if x < w && y < h {
                            let o = (y * w + x) * 4;
                            out[o..o + 4].copy_from_slice(&px[(yy * 4 + xx) * 4..][..4]);
                        }
                    }
                }
            }
            out
        }
    };
    Ok(Some(Picture {
        width: t.width,
        height: t.height,
        rgba,
    }))
}

/// The texture references of a material that a face draws with its band added: the base texture, the paint
/// variants, and the same of the texture swapped in while braking.
fn banded(m: &Material) -> impl Iterator<Item = &TexRef> {
    m.texture
        .iter()
        .chain(&m.variants)
        .chain(m.alt.iter().flat_map(|a| a.texture.iter().chain(&a.variants)))
}

/// Every palette group in use: (texture, first palette), in order. A group is what a material names; the
/// reflection picture counts too (drawn with no band).
pub(crate) fn groups(sets: &[&MeshSet], textures: &TexSet) -> Vec<TexRef> {
    let mut out = std::collections::BTreeSet::new();
    for set in sets {
        for m in &set.materials {
            for t in banded(m).chain(m.reflection.iter().map(|r| &r.0)) {
                let palette = textures.textures.get(t.texture as usize).map(|x| matches!(x.pixels, Pixels::Palette { .. }));
                if palette == Some(true) {
                    out.insert((t.texture, t.palette));
                }
            }
        }
    }
    out.into_iter().map(|(texture, palette)| TexRef { texture, palette }).collect()
}

/// For each texel of palette group `group`, the band of the face that covers it (0 under no face). A texel whose
/// center is in a face's UV triangle is that face's (the first such face); a texel in no face is the first
/// face's that passes within three quarters of a texel of its center, so the texels along a face's edge, which
/// the game samples too, go with that face.
pub(crate) fn bands(sets: &[&MeshSet], group: TexRef, width: u32, height: u32) -> Vec<u16> {
    let (w, h) = (width as usize, height as usize);
    let mut map = vec![0u16; w * h];
    let mut done = vec![false; w * h];
    let mut tris: Vec<([[f64; 2]; 3], u16)> = Vec::new();
    for set in sets {
        for mesh in &set.meshes {
            let Some(uvs) = &mesh.uvs else { continue };
            for r in &mesh.ranges {
                let Some(m) = set.materials.get(r.material as usize) else { continue };
                if !banded(m).any(|t| *t == group) {
                    continue;
                }
                let (first, count) = (r.first as usize, r.count as usize);
                for k in (first..first.saturating_add(count)).step_by(3) {
                    let corner = |i: usize| -> Option<[f64; 2]> {
                        let v = match &mesh.indices {
                            Indices::U16(x) => usize::from(*x.get(k + i)?),
                            Indices::U32(x) => *x.get(k + i)? as usize,
                        };
                        let uv = uvs.get(v)?;
                        (uv[0].is_finite() && uv[1].is_finite())
                            .then(|| [f64::from(uv[0]) * w as f64, f64::from(uv[1]) * h as f64])
                    };
                    let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else { continue };
                    tris.push(([a, b, c], r.band));
                }
            }
        }
    }
    for grow in [0.0, 0.75] {
        for (t, band) in &tris {
            cover(t, grow, w, h, |at| {
                if !done[at] {
                    done[at] = true;
                    map[at] = *band;
                }
            });
        }
    }
    map
}

/// Calls `hit` for every texel whose center is within `grow` of the triangle `t` (texel units).
fn cover(t: &[[f64; 2]; 3], grow: f64, w: usize, h: usize, mut hit: impl FnMut(usize)) {
    let lo = |k: usize| t.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min) - grow;
    let hi = |k: usize| t.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max) + grow;
    let clamp = |x: f64, n: usize| x.floor().clamp(0.0, n as f64 - 1.0) as usize;
    if w == 0 || h == 0 || hi(0) < 0.0 || hi(1) < 0.0 || lo(0) >= w as f64 || lo(1) >= h as f64 {
        return;
    }
    let (x0, x1, y0, y1) = (clamp(lo(0), w), clamp(hi(0), w), clamp(lo(1), h), clamp(hi(1), h));
    // A box wider than the picture in both ways (UVs far outside 0..1) still ends: it is clamped above.
    let area = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
    let sign = if area < 0.0 { -1.0 } else { 1.0 };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = [x as f64 + 0.5, y as f64 + 0.5];
            let inside = (0..3).all(|e| {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt();
                if len == 0.0 {
                    return true;
                }
                // How far the center is on the inner side of this edge.
                sign * (dx * (p[1] - a[1]) - dy * (p[0] - a[0])) / len >= -grow
            });
            if inside {
                hit(y * w + x);
            }
        }
    }
}

/// The palette a texel of band `band` reads in group `first`: that palette, or the texture's first when it is past
/// the texture's palettes (the renderer's rule).
fn palette_at(palettes: &[Vec<[u8; 4]>], first: u16, band: u16) -> usize {
    let p = usize::from(first) + usize::from(band);
    if p < palettes.len() { p } else { 0 }
}

/// Palette group `group` of a palette texture as a true-color picture under the band map `bands`.
pub(crate) fn compose(t: &Texture, group: u16, bands: &[u16]) -> Result<Picture, String> {
    let Pixels::Palette {
        bits,
        indices,
        palettes,
    } = &t.pixels
    else {
        return Err(format!("texture {}: not a palette picture", t.name));
    };
    let (w, h) = (t.width as usize, t.height as usize);
    let stride = stride_of(*bits, t.width);
    if w == 0 || h == 0 || bands.len() != w * h || palettes.is_empty() {
        return Err(format!("texture {}: size {w} x {h}", t.name));
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let i = index_at(*bits, indices, stride, x, y).ok_or_else(|| format!("texture {}: cut short", t.name))?;
            let pal = &palettes[palette_at(palettes, group, bands[y * w + x])];
            rgba.extend_from_slice(pal.get(usize::from(i)).unwrap_or(&[0, 0, 0, 0]));
        }
    }
    Ok(Picture {
        width: t.width,
        height: t.height,
        rgba,
    })
}

/// A picture's file name: `t<NN>.png`, or `t<NN>.p<PP>.png` for a palette group.
pub(crate) fn file_name(texture: u32, group: Option<u16>) -> String {
    match group {
        Some(g) => format!("textures/t{texture:02}.p{g:02}.png"),
        None => format!("textures/t{texture:02}.png"),
    }
}

/// The changed texels of one picture: a box and a mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// Which texture of the `TexSet`.
    pub texture: u32,
    /// The palette group, for a palette texture.
    pub group: Option<u16>,
    /// The box's left edge.
    pub x: u32,
    /// The box's top edge.
    pub y: u32,
    /// The box's width.
    pub w: u32,
    /// The box's height.
    pub h: u32,
    /// The box's texels, RGBA; a texel outside the mask is 0.
    pub rgba: Vec<u8>,
    /// One bit a texel of the box, rows from the top, each row from bit 0 of its first byte: 1 = the player's.
    pub mask: Vec<u8>,
}

/// A picture of another size than its texture's: the whole new picture (true-color textures only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resized {
    /// Which texture of the `TexSet`.
    pub texture: u32,
    /// The new picture.
    pub picture: Picture,
}

/// A change to a texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TexOp {
    /// Changed texels of a picture of the same size.
    Patch(Patch),
    /// A true-color picture of a new size.
    Resized(Resized),
}

fn same_texel(a: &[u8], b: &[u8]) -> bool {
    a == b || (a[3] == 0 && b[3] == 0)
}

/// The texels of `new` that differ from `base` as a patch; None when none does. Both are the same size.
pub(crate) fn patch(texture: u32, group: Option<u16>, base: &Picture, new: &Picture) -> Option<Patch> {
    let (w, h) = (base.width as usize, base.height as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for (k, (a, b)) in base.rgba.chunks_exact(4).zip(new.rgba.chunks_exact(4)).enumerate() {
        if !same_texel(a, b) {
            let (x, y) = (k % w, k / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 == usize::MAX || h == 0 {
        return None;
    }
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    let row = pw.div_ceil(8);
    let mut rgba = vec![0u8; pw * ph * 4];
    let mut mask = vec![0u8; row * ph];
    for y in 0..ph {
        for x in 0..pw {
            let o = ((y0 + y) * w + x0 + x) * 4;
            if !same_texel(&base.rgba[o..o + 4], &new.rgba[o..o + 4]) {
                // (a texel made clear carries no color: what was under it is the game's, and stays the game's)
                if new.rgba[o + 3] != 0 {
                    rgba[(y * pw + x) * 4..][..4].copy_from_slice(&new.rgba[o..o + 4]);
                }
                mask[y * row + x / 8] |= 1 << (x % 8);
            }
        }
    }
    Some(Patch {
        texture,
        group,
        x: x0 as u32,
        y: y0 as u32,
        w: pw as u32,
        h: ph as u32,
        rgba,
        mask,
    })
}

/// `base` with the patch's masked texels put on it. An error when the patch does not fit the picture.
pub(crate) fn patched(base: &Picture, p: &Patch) -> Result<Picture, String> {
    let (w, h) = (base.width as usize, base.height as usize);
    let (px, py, pw, ph) = (p.x as usize, p.y as usize, p.w as usize, p.h as usize);
    let row = pw.div_ceil(8);
    let fits = pw > 0
        && ph > 0
        && px.checked_add(pw).is_some_and(|e| e <= w)
        && py.checked_add(ph).is_some_and(|e| e <= h)
        && p.rgba.len() == pw * ph * 4
        && p.mask.len() == row * ph;
    if !fits {
        return Err("a texture patch does not fit its picture".to_string());
    }
    let mut out = base.clone();
    for y in 0..ph {
        for x in 0..pw {
            if p.mask[y * row + x / 8] & (1 << (x % 8)) != 0 {
                let o = ((py + y) * w + px + x) * 4;
                let texel = &p.rgba[(y * pw + x) * 4..][..4];
                // A texel made clear keeps the picture's own color under it, so an edge beside it draws as before.
                if texel[3] == 0 {
                    out.rgba[o + 3] = 0;
                } else {
                    out.rgba[o..o + 4].copy_from_slice(texel);
                }
            }
        }
    }
    Ok(out)
}

/// The (palette, index) each texel of palette group `group` reads under the band map `bands`: what [`compose`]
/// colors it by.
pub(crate) fn keys(t: &Texture, group: u16, bands: &[u16]) -> Result<Vec<(u16, u8)>, String> {
    let Pixels::Palette { bits, indices, palettes } = &t.pixels else {
        return Err(format!("texture {}: not a palette picture", t.name));
    };
    let (w, h) = (t.width as usize, t.height as usize);
    let stride = stride_of(*bits, t.width);
    if w == 0 || h == 0 || bands.len() != w * h || palettes.is_empty() {
        return Err(format!("texture {}: size {w} x {h}", t.name));
    }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let i = index_at(*bits, indices, stride, x, y).ok_or_else(|| format!("texture {}: cut short", t.name))?;
            let pal = u16::try_from(palette_at(palettes, group, bands[y * w + x])).map_err(|_| format!("texture {}: too many palettes", t.name))?;
            out.push((pal, i));
        }
    }
    Ok(out)
}

/// A changed palette entry of a picture: (palette, index, the new color; a clear one is all 0).
pub(crate) type Entry = (u16, u8, [u8; 4]);

/// `base` with the palette `entries` put on it: every texel whose key (`keys`, a texel each) an entry names takes
/// the entry's color. An error for an entry that names no texel of the picture, or one named twice.
pub(crate) fn with_entries(base: &Picture, keys: &[(u16, u8)], entries: &[Entry]) -> Result<Picture, String> {
    if keys.len() * 4 != base.rgba.len() {
        return Err("a palette change does not fit its picture".to_string());
    }
    let mut of: BTreeMap<(u16, u8), ([u8; 4], bool)> = BTreeMap::new();
    for (pal, i, c) in entries {
        if of.insert((*pal, *i), (*c, false)).is_some() {
            return Err(format!("color {pal}:{i} is changed twice"));
        }
    }
    let mut out = base.clone();
    for (key, texel) in keys.iter().zip(out.rgba.chunks_exact_mut(4)) {
        if let Some((c, used)) = of.get_mut(key) {
            *used = true;
            // A texel made clear keeps the picture's own color under it, as a patch's does.
            if c[3] == 0 {
                texel[3] = 0;
            } else {
                texel.copy_from_slice(c);
            }
        }
    }
    match of.iter().find(|(_, (_, used))| !used) {
        Some(((pal, i), _)) => Err(format!("{pal}:{i} is no color of the picture")),
        None => Ok(out),
    }
}

/// The patch `p` of `base` as changed palette entries: Some when every texel still follows its key (a recolor
/// or a tint), so that the entries alone give the patch again. None when the player painted a pattern of their own.
pub(crate) fn entries(base: &Picture, keys: &[(u16, u8)], p: &Patch) -> Option<Vec<Entry>> {
    let new = patched(base, p).ok()?;
    if keys.len() * 4 != base.rgba.len() {
        return None;
    }
    let mut of: BTreeMap<(u16, u8), ([u8; 4], bool)> = BTreeMap::new();
    for (k, key) in keys.iter().enumerate() {
        let (a, b) = (&base.rgba[k * 4..k * 4 + 4], &new.rgba[k * 4..k * 4 + 4]);
        let now = (if b[3] == 0 { [0; 4] } else { [b[0], b[1], b[2], b[3]] }, !same_texel(a, b));
        match of.get(key) {
            Some(was) if *was != now => return None,
            Some(_) => {}
            None => {
                of.insert(*key, now);
            }
        }
    }
    let out: Vec<Entry> = of.into_iter().filter(|(_, (_, changed))| *changed).map(|((pal, i), (c, _))| (pal, i, c)).collect();
    let back = with_entries(base, keys, &out).ok()?;
    (patch(p.texture, p.group, base, &back).as_ref() == Some(p)).then_some(out)
}

/// Colors merged because a part of a palette picture held more than its palette does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    /// The texture.
    pub texture: u32,
    /// The palette group.
    pub group: u16,
    /// The band (the part of the picture).
    pub band: u16,
    /// How many colors the player's picture has there.
    pub colors: usize,
    /// How many the palette holds.
    pub holds: usize,
}

/// What [`apply`] did beyond the plain case, for the check's notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// Parts whose colors were merged (a warning).
    pub merged: Vec<Merged>,
    /// True-color textures stored again (a warning on GT3 and GT4: packed again).
    pub stored_again: Vec<u32>,
    /// Palette groups that became textures of their own: (texture, group, the new texture).
    pub new_textures: Vec<(u32, u16, u32)>,
}

/// How a true-color picture is stored: the title's own encoder (width, height, RGBA).
pub(crate) type Encode<'a> = &'a dyn Fn(u32, u32, &[u8]) -> Pixels;

/// Stores a picture as plain RGBA: the encoder for titles with none of their own, and for tests.
pub fn plain(_: u32, _: u32, rgba: &[u8]) -> Pixels {
    Pixels::Rgba8(rgba.to_vec())
}

/// Every texture reference of the sets' materials that names a picture a face draws, for repointing.
fn refs_mut<'a>(sets: &'a mut [&mut MeshSet]) -> impl Iterator<Item = &'a mut TexRef> {
    sets.iter_mut().flat_map(|s| s.materials.iter_mut()).flat_map(|m| {
        m.texture
            .iter_mut()
            .chain(m.variants.iter_mut())
            .chain(m.alt.iter_mut().flat_map(|a| a.texture.iter_mut().chain(a.variants.iter_mut())))
            .chain(m.reflection.iter_mut().map(|r| &mut r.0))
    })
}

/// Puts the texture changes on `textures`, repointing the sets' materials where a palette group becomes a
/// texture of its own. Band maps are taken from the sets as they are before any change.
pub(crate) fn apply(
    sets: &mut [&mut MeshSet],
    textures: &mut TexSet,
    ops: &[TexOp],
    encode: Encode<'_>,
) -> Result<Notes, String> {
    let mut notes = Notes::default();
    for op in ops {
        match op {
            TexOp::Resized(r) => {
                let t = textures
                    .textures
                    .get_mut(r.texture as usize)
                    .ok_or_else(|| format!("no texture {}", r.texture))?;
                let p = &r.picture;
                let ok = p.width >= 1
                    && p.height >= 1
                    && p.width <= MAX_SIDE
                    && p.height <= MAX_SIDE
                    && p.rgba.len() == p.width as usize * p.height as usize * 4;
                if !ok || matches!(t.pixels, Pixels::Palette { .. }) {
                    return Err(format!("texture {}: a picture of another size cannot be used here", r.texture));
                }
                t.width = p.width;
                t.height = p.height;
                t.pixels = encode(p.width, p.height, &p.rgba);
                notes.stored_again.push(r.texture);
            }
            TexOp::Patch(p) => {
                let t = textures
                    .textures
                    .get(p.texture as usize)
                    .ok_or_else(|| format!("no texture {}", p.texture))?;
                match (p.group, decode(t)?) {
                    (None, Some(base)) => {
                        let new = patched(&base, p)?;
                        textures.textures[p.texture as usize].pixels = encode(new.width, new.height, &new.rgba);
                        notes.stored_again.push(p.texture);
                    }
                    (Some(group), None) => {
                        let shared: Vec<&MeshSet> = sets.iter().map(|s| &**s).collect();
                        let map = bands(&shared, TexRef { texture: p.texture, palette: group }, t.width, t.height);
                        let new = patched(&compose(t, group, &map)?, p)?;
                        palette_picture(sets, textures, p.texture, group, &map, &new, &mut notes)?;
                    }
                    _ => return Err(format!("texture {}: the patch is for another kind of picture", p.texture)),
                }
            }
        }
    }
    Ok(notes)
}

/// Puts the repainted picture `new` of palette group `group` back: by palette entries when the pattern is the
/// same, else as a new texture.
fn palette_picture(
    sets: &mut [&mut MeshSet],
    textures: &mut TexSet,
    texture: u32,
    group: u16,
    map: &[u16],
    new: &Picture,
    notes: &mut Notes,
) -> Result<(), String> {
    let t = &textures.textures[texture as usize];
    let Pixels::Palette {
        bits,
        indices,
        palettes,
    } = &t.pixels
    else {
        return Err(format!("texture {texture}: not a palette picture"));
    };
    let (bits, w, h) = (*bits, t.width as usize, t.height as usize);
    let stride = stride_of(bits, t.width);
    let holds = 1usize << bits;
    // The new color of each (palette, index) the picture shows, while each has one.
    let mut entry: BTreeMap<(usize, u8), [u8; 4]> = BTreeMap::new();
    let mut same_pattern = usize::from(group) < palettes.len();
    'texels: for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            let i = index_at(bits, indices, stride, x, y).ok_or("a palette picture is cut short")?;
            let pal = usize::from(group) + usize::from(map[k]);
            let c: [u8; 4] = [new.rgba[k * 4], new.rgba[k * 4 + 1], new.rgba[k * 4 + 2], new.rgba[k * 4 + 3]];
            if pal >= palettes.len() || usize::from(i) >= palettes[pal].len() {
                same_pattern = false;
                break 'texels;
            }
            match entry.get(&(pal, i)) {
                Some(old) if !same_texel(old, &c) => {
                    same_pattern = false;
                    break 'texels;
                }
                Some(_) => {}
                None => {
                    entry.insert((pal, i), c);
                }
            }
        }
    }
    if same_pattern {
        let Pixels::Palette { palettes, .. } = &mut textures.textures[texture as usize].pixels else {
            return Err(format!("texture {texture}: not a palette picture"));
        };
        for ((pal, i), c) in entry {
            let old = &mut palettes[pal][usize::from(i)];
            if !same_texel(old, &c) {
                *old = c;
            }
        }
        return Ok(());
    }
    // A texture of its own: a palette for each band, the band's texels cut down to what a palette holds.
    let top = usize::from(map.iter().copied().max().unwrap_or(0));
    let mut new_palettes: Vec<Vec<[u8; 4]>> = Vec::with_capacity(top + 1);
    let mut new_indices = vec![0u8; stride * h];
    for band in 0..=top {
        let texels: Vec<usize> = (0..w * h).filter(|k| usize::from(map[*k]) == band).collect();
        let colors: Vec<[u8; 4]> = texels
            .iter()
            .map(|k| {
                let c = [new.rgba[k * 4], new.rgba[k * 4 + 1], new.rgba[k * 4 + 2], new.rgba[k * 4 + 3]];
                // Every clear texel is the one clear color.
                if c[3] == 0 { [0, 0, 0, 0] } else { c }
            })
            .collect();
        let mut distinct: Vec<[u8; 4]> = colors.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let pal = if distinct.len() > holds {
            notes.merged.push(Merged {
                texture,
                group,
                band: band as u16,
                colors: distinct.len(),
                holds,
            });
            median_cut(&colors, holds)
        } else if distinct.is_empty() {
            // A band no texel is under: the base's palette, so nothing reads a palette that is not there.
            palettes[palette_at(palettes, group, band as u16)].clone()
        } else {
            distinct
        };
        for (k, c) in texels.iter().zip(&colors) {
            let i = nearest(&pal, c) as u8;
            let (x, y) = (k % w, k / w);
            match bits {
                4 => new_indices[y * stride + x / 2] |= if x.is_multiple_of(2) { i & 15 } else { (i & 15) << 4 },
                _ => new_indices[y * stride + x] = i,
            }
        }
        let mut pal = pal;
        pal.resize(holds, [0, 0, 0, 0]);
        new_palettes.push(pal);
    }
    let made = Texture {
        name: format!("{}.p{group:02}", t.name),
        width: t.width,
        height: t.height,
        mips: t.mips,
        pixels: Pixels::Palette {
            bits,
            indices: new_indices,
            palettes: new_palettes,
        },
    };
    let at = u32::try_from(textures.textures.len()).map_err(|_| "too many textures")?;
    textures.textures.push(made);
    let from = TexRef { texture, palette: group };
    for r in refs_mut(sets) {
        if *r == from {
            *r = TexRef { texture: at, palette: 0 };
        }
    }
    notes.new_textures.push((texture, group, at));
    Ok(())
}

fn dist(a: &[u8; 4], b: &[u8; 4]) -> u32 {
    (0..4).map(|k| (i32::from(a[k]) - i32::from(b[k])).unsigned_abs().pow(2)).sum()
}

/// The entry of `pal` closest to `c` (the first on a tie).
fn nearest(pal: &[[u8; 4]], c: &[u8; 4]) -> usize {
    let mut best = (u32::MAX, 0);
    for (k, p) in pal.iter().enumerate() {
        let d = dist(p, c);
        if d < best.0 {
            best = (d, k);
        }
    }
    best.1
}

/// `n` colors for `colors` by median cut: the box with the longest side is split at its middle texel until there
/// are `n`; each box gives its mean. The same input gives the same palette.
fn median_cut(colors: &[[u8; 4]], n: usize) -> Vec<[u8; 4]> {
    let mut boxes: Vec<Vec<[u8; 4]>> = vec![colors.to_vec()];
    while boxes.len() < n {
        // The box and channel with the widest range (the first on a tie); a box of one color cannot be split.
        let mut pick: Option<(u8, usize, usize)> = None;
        for (k, b) in boxes.iter().enumerate() {
            for ch in 0..4 {
                let lo = b.iter().map(|c| c[ch]).min().unwrap_or(0);
                let hi = b.iter().map(|c| c[ch]).max().unwrap_or(0);
                if hi > lo && pick.is_none_or(|p| hi - lo > p.0) {
                    pick = Some((hi - lo, k, ch));
                }
            }
        }
        let Some((_, k, ch)) = pick else { break };
        let mut b = boxes.swap_remove(k);
        b.sort_unstable_by_key(|c| (c[ch], *c));
        // Split between two different values, as near the middle as there is one.
        let mid = b.len() / 2;
        let cut = (mid..b.len())
            .find(|i| b[*i][ch] != b[*i - 1][ch])
            .or_else(|| (1..mid).rev().find(|i| b[*i][ch] != b[*i - 1][ch]))
            .unwrap_or(mid);
        let upper = b.split_off(cut);
        boxes.push(b);
        boxes.push(upper);
    }
    let mut out: Vec<[u8; 4]> = boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let mut sum = [0u64; 4];
            for c in b {
                for k in 0..4 {
                    sum[k] += u64::from(c[k]);
                }
            }
            let n = b.len() as u64;
            [0, 1, 2, 3].map(|k| ((sum[k] + n / 2) / n) as u8)
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
pub(crate) mod tests;
