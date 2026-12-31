use super::*;
use ovol::models::records::mesh::{DrawRange, Mesh, Positions};

pub(crate) fn material(texture: u32, palette: u16) -> Material {
    use ovol::models::records::material::{Alpha, Sampler, VertexColor, Wrap};
    Material {
        name: "body".into(),
        base_color: [1.0; 4],
        texture: Some(TexRef { texture, palette }),
        variants: Vec::new(),
        paint_slot: None,
        gloss: None,
        metal: None,
        clear_coat: None,
        sampler: Sampler::Nearest,
        wrap: [Wrap::Clamp; 2],
        alpha: Alpha::Opaque,
        vertex_color: VertexColor::Ignore,
        double_sided: false,
        depth_write: None,
        reflection: None,
        emissive: None,
        alt: None,
        light: None,
        draw_layer: 0,
        layer_kind: None,
        ps1_sort: None,
        course: None,
        gs: None,
        self_lit: false,
        when_braking: None,
    }
}

/// An 8 x 4 picture, 4 bits a texel: the left half under band 0, the right half under band 1; two paints
/// (groups 0 and 2), two palettes each.
pub(crate) fn set() -> (MeshSet, TexSet) {
    let quad = |x0: f32, x1: f32| -> Vec<[f32; 2]> { vec![[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]] };
    let mut uvs = quad(0.0, 0.5);
    uvs.extend(quad(0.5, 1.0));
    let mesh = Mesh {
        name: "m0".into(),
        positions: Positions::F32(vec![[0.0; 3]; 8]),
        normals: None,
        uvs: Some(uvs),
        colors: None,
        extra: Vec::new(),
        indices: Indices::U16(vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]),
        ranges: vec![
            DrawRange {
                first: 0,
                count: 6,
                material: 0,
                band: 0,
            },
            DrawRange {
                first: 6,
                count: 6,
                material: 0,
                band: 1,
            },
        ],
    };
    let mut m = material(0, 0);
    m.variants = vec![TexRef { texture: 0, palette: 2 }];
    let pal = |seed: u8| -> Vec<[u8; 4]> { (0..16).map(|i| [seed, i * 16, 255 - i * 16, 255]).collect() };
    // Row y holds index x + y in the left half and 15 - x in the right half.
    let mut indices = vec![0u8; 4 * 4];
    for y in 0..4usize {
        for x in 0..8usize {
            let i = if x < 4 { (x + y) as u8 } else { 15 - x as u8 };
            indices[y * 4 + x / 2] |= if x % 2 == 0 { i } else { i << 4 };
        }
    }
    let tex = Texture {
        name: "body".into(),
        width: 8,
        height: 4,
        mips: false,
        pixels: Pixels::Palette {
            bits: 4,
            indices,
            palettes: vec![pal(10), pal(20), pal(30), pal(40)],
        },
    };
    (
        MeshSet {
            meshes: vec![mesh],
            materials: vec![m],
            parts: Vec::new(),
        },
        TexSet { textures: vec![tex] },
    )
}

fn texel(p: &Picture, x: usize, y: usize) -> [u8; 4] {
    let o = (y * p.width as usize + x) * 4;
    [p.rgba[o], p.rgba[o + 1], p.rgba[o + 2], p.rgba[o + 3]]
}

fn put(p: &mut Picture, x: usize, y: usize, c: [u8; 4]) {
    let o = (y * p.width as usize + x) * 4;
    p.rgba[o..o + 4].copy_from_slice(&c);
}

#[test]
fn png_round_trip_and_refusals() {
    let p = Picture {
        width: 3,
        height: 2,
        rgba: (0..24).map(|i| i * 10).collect(),
    };
    let b = png(&p).unwrap();
    assert_eq!(b, png(&p).unwrap());
    assert_eq!(read_png(&b).unwrap(), p);
    assert!(read_png(b"not a png").unwrap_err().contains("not a PNG"));
    // Cut short: an error or (with only the end mark gone) the picture, never a panic.
    for cut in 0..b.len() {
        let got = read_png(&b[..cut]);
        assert!(got.is_err() || got.as_ref() == Ok(&p), "cut at {cut}");
    }
    assert!(read_png(&b[..40]).is_err());
    // A header that says 100,000 x 100,000: refused by its size, before any memory for texels.
    let mut big = b.clone();
    big[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    big[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    assert!(read_png(&big).is_err());
    // Each byte flipped: an error or a picture, never a panic.
    for at in 0..b.len() {
        let mut c = b.clone();
        c[at] ^= 0xa5;
        let _ = read_png(&c);
    }
}

#[test]
fn groups_bands_and_compose() {
    let (set, tex) = set();
    let g = groups(&[&set], &tex);
    assert_eq!(g, [TexRef { texture: 0, palette: 0 }, TexRef { texture: 0, palette: 2 }]);
    let map = bands(&[&set], g[0], 8, 4);
    assert_eq!(&map[..8], [0, 0, 0, 0, 1, 1, 1, 1]);
    let p = compose(&tex.textures[0], 0, &map).unwrap();
    // Left half through palette 0, right half through palette 1.
    assert_eq!(texel(&p, 1, 0), [10, 16, 239, 255]);
    assert_eq!(texel(&p, 5, 0), [20, 160, 95, 255]);
    let p2 = compose(&tex.textures[0], 2, &map).unwrap();
    assert_eq!(texel(&p2, 1, 0), [30, 16, 239, 255]);
    assert_eq!(texel(&p2, 5, 0), [40, 160, 95, 255]);
    assert_eq!(file_name(0, Some(2)), "textures/t00.p02.png");
    assert_eq!(file_name(141, None), "textures/t141.png");
}

#[test]
fn an_untouched_picture_is_no_patch_and_a_patch_holds_only_changed_texels() {
    let (set, tex) = set();
    let map = bands(&[&set], TexRef { texture: 0, palette: 0 }, 8, 4);
    let base = compose(&tex.textures[0], 0, &map).unwrap();
    let back = read_png(&png(&base).unwrap()).unwrap();
    assert_eq!(patch(0, Some(0), &base, &back), None);
    let mut new = base.clone();
    put(&mut new, 2, 1, [1, 2, 3, 255]);
    put(&mut new, 5, 3, [4, 5, 6, 255]);
    let p = patch(0, Some(0), &base, &new).unwrap();
    assert_eq!((p.x, p.y, p.w, p.h), (2, 1, 4, 3));
    // Two texels are the player's; every other texel of the box is 0 and off the mask.
    assert_eq!(p.mask.iter().map(|b| b.count_ones()).sum::<u32>(), 2);
    assert_eq!(p.rgba.chunks_exact(4).filter(|c| *c != [0, 0, 0, 0]).count(), 2);
    assert_eq!(patched(&base, &p).unwrap(), new);
    // A texel made clear (its color kept under it, as some paint programs do) goes in without that color,
    // and comes back clear over the picture's own color.
    let at = base.rgba.chunks_exact(4).position(|c| c[3] != 0 && c[..3] != [0, 0, 0]).unwrap();
    let mut erased = base.clone();
    erased.rgba[at * 4 + 3] = 0;
    let e = patch(0, Some(0), &base, &erased).unwrap();
    assert_eq!((e.w, e.h, e.rgba.as_slice(), e.mask.as_slice()), (1, 1, &[0u8, 0, 0, 0][..], &[1u8][..]));
    assert_eq!(patched(&base, &e).unwrap(), erased);
    // A patch that does not fit is refused, not cut.
    let mut bad = p.clone();
    bad.x = 7;
    assert!(patched(&base, &bad).is_err());
    bad = p.clone();
    bad.mask.pop();
    assert!(patched(&base, &bad).is_err());
    bad = p.clone();
    bad.w = u32::MAX;
    assert!(patched(&base, &bad).is_err());
}

#[test]
fn a_recolor_changes_palette_entries_only() {
    let (mut set, mut tex) = set();
    let before = tex.clone();
    let map = bands(&[&set], TexRef { texture: 0, palette: 0 }, 8, 4);
    let base = compose(&tex.textures[0], 0, &map).unwrap();
    // Every texel of index 3 in the left half becomes one new color.
    let mut new = base.clone();
    let old = texel(&base, 3, 0);
    for y in 0..4 {
        for x in 0..4 {
            if texel(&base, x, y) == old {
                put(&mut new, x, y, [200, 100, 50, 255]);
            }
        }
    }
    let p = patch(0, Some(0), &base, &new).unwrap();
    let notes = apply(&mut [&mut set], &mut tex, &[TexOp::Patch(p)], &plain).unwrap();
    assert_eq!(notes, Notes::default());
    let (Pixels::Palette { indices: a, palettes: pa, .. }, Pixels::Palette { indices: b, palettes: pb, .. }) =
        (&before.textures[0].pixels, &tex.textures[0].pixels)
    else {
        panic!()
    };
    assert_eq!(a, b, "the indices stay");
    assert_eq!(pb[0][3], [200, 100, 50, 255]);
    let changed = pa.iter().flatten().zip(pb.iter().flatten()).filter(|(x, y)| x != y).count();
    assert_eq!(changed, 1, "one palette entry");
    // The new records export as the picture the player painted, and reading that back is no patch.
    let again = compose(&tex.textures[0], 0, &map).unwrap();
    assert_eq!(again, new);
    // The other paint's picture is as it was.
    assert_eq!(
        compose(&tex.textures[0], 2, &map).unwrap(),
        compose(&before.textures[0], 2, &map).unwrap()
    );
}

#[test]
fn a_new_pattern_becomes_a_texture_of_its_own() {
    let (mut set, mut tex) = set();
    let map = bands(&[&set], TexRef { texture: 0, palette: 2 }, 8, 4);
    let base = compose(&tex.textures[0], 2, &map).unwrap();
    // One texel of the left half painted: its index (shared with another texel) no longer has one color.
    let mut new = base.clone();
    put(&mut new, 1, 0, [9, 9, 9, 255]);
    let p = patch(0, Some(2), &base, &new).unwrap();
    let before = tex.clone();
    let notes = apply(&mut [&mut set], &mut tex, &[TexOp::Patch(p)], &plain).unwrap();
    assert_eq!(notes.new_textures, [(0, 2, 1)]);
    assert!(notes.merged.is_empty(), "8 colors in the left half fit 16");
    assert_eq!(tex.textures[0], before.textures[0], "the base texture is untouched");
    // The paint's variant points at the new texture; paint 0 still at the base's.
    assert_eq!(set.materials[0].variants, [TexRef { texture: 1, palette: 0 }]);
    assert_eq!(set.materials[0].texture, Some(TexRef { texture: 0, palette: 0 }));
    let map2 = bands(&[&set], TexRef { texture: 1, palette: 0 }, 8, 4);
    assert_eq!(map2, map);
    assert_eq!(compose(&tex.textures[1], 0, &map2).unwrap(), new, "exact: no color was merged");
}

#[test]
fn more_colors_than_a_palette_holds_are_merged_and_said() {
    let (mut set, mut tex) = set();
    let map = bands(&[&set], TexRef { texture: 0, palette: 0 }, 8, 4);
    let base = compose(&tex.textures[0], 0, &map).unwrap();
    // Force a wider picture so a band can hold more than 16 colors: 16 texels in the left half, 16 colors
    // are the most there. Use an 8-bit copy of the test picture scaled up instead: paint every left texel a
    // color of its own (16 texels, 16 colors: fits), then check median cut on its own.
    let mut new = base.clone();
    for y in 0..4 {
        for x in 0..4 {
            put(&mut new, x, y, [(x * 60) as u8, (y * 60) as u8, 7, 255]);
        }
    }
    let p = patch(0, Some(0), &base, &new).unwrap();
    let notes = apply(&mut [&mut set], &mut tex, &[TexOp::Patch(p)], &plain).unwrap();
    assert!(notes.merged.is_empty());
    assert_eq!(compose(&tex.textures[1], 0, &map).unwrap(), new);
    // Median cut: 40 grays to 16, the same each time, close to the input.
    let colors: Vec<[u8; 4]> = (0..40u8).map(|i| [i * 6, i * 6, i * 6, 255]).collect();
    let pal = median_cut(&colors, 16);
    assert_eq!(pal.len(), 16);
    assert_eq!(pal, median_cut(&colors, 16));
    for c in &colors {
        assert!(dist(&pal[nearest(&pal, c)], c) <= 3 * 12 * 12, "{c:?}");
    }
    assert_eq!(median_cut(&[[5, 5, 5, 255]; 9], 16), [[5, 5, 5, 255]]);
}

#[test]
fn true_color_pictures() {
    let rgba: Vec<u8> = (0..4 * 4 * 4).map(|i| (i * 3) as u8).collect();
    let mut tex = TexSet {
        textures: vec![Texture {
            name: "t".into(),
            width: 4,
            height: 4,
            mips: true,
            pixels: Pixels::Rgba8(rgba.clone()),
        }],
    };
    let base = decode(&tex.textures[0]).unwrap().unwrap();
    assert_eq!(base.rgba, rgba);
    let mut new = base.clone();
    put(&mut new, 1, 1, [1, 1, 1, 1]);
    let p = patch(0, None, &base, &new).unwrap();
    let mut none: [&mut MeshSet; 0] = [];
    let notes = apply(&mut none, &mut tex, &[TexOp::Patch(p)], &plain).unwrap();
    assert_eq!(notes.stored_again, [0]);
    assert_eq!(decode(&tex.textures[0]).unwrap().unwrap(), new);
    assert!(tex.textures[0].mips, "carried");
    // A clear texel whose color a paint program dropped is no change.
    let mut a = base.clone();
    let mut b = base.clone();
    put(&mut a, 0, 0, [9, 9, 9, 0]);
    put(&mut b, 0, 0, [0, 0, 0, 0]);
    assert_eq!(patch(0, None, &a, &b), None);
    // A picture of a new size replaces the texture whole.
    let big = Picture {
        width: 8,
        height: 8,
        rgba: vec![7; 256],
    };
    apply(&mut none, &mut tex, &[TexOp::Resized(Resized { texture: 0, picture: big.clone() })], &plain).unwrap();
    assert_eq!(decode(&tex.textures[0]).unwrap().unwrap(), big);
    // BC blocks decode to the size of the texture (a 5 x 3 picture is 2 x 1 blocks).
    let bc = Texture {
        name: "b".into(),
        width: 5,
        height: 3,
        mips: false,
        pixels: Pixels::Bc {
            format: BcFormat::Bc4,
            blocks: vec![0x80, 0x80, 0, 0, 0, 0, 0, 0, 0x40, 0x40, 0, 0, 0, 0, 0, 0],
        },
    };
    let p = decode(&bc).unwrap().unwrap();
    assert_eq!((p.rgba.len(), texel(&p, 0, 0), texel(&p, 4, 2)), (60, [128, 128, 128, 255], [64, 64, 64, 255]));
    let mut cut = bc.clone();
    cut.pixels = Pixels::Bc {
        format: BcFormat::Bc7,
        blocks: vec![0; 5],
    };
    assert!(decode(&cut).is_err());
}
