use super::super::texture::Pixels;
use super::*;
use crate::format::codec::{decode_blocks, encode_blocks};

fn sample() -> Ui2d {
    let rect = Rect { x: 0, y: 0, w: 2, h: 2 };
    Ui2d {
        id: "test-ui2d".into(),
        images: vec![Texture {
            name: "sheet".into(),
            width: 4,
            height: 2,
            mips: false,
            pixels: Pixels::Palette {
                bits: 4,
                indices: vec![0x10, 0x32, 0x54, 0x76],
                palettes: vec![vec![[0, 0, 0, 0], [255, 255, 255, 255]], vec![[0; 4], [8, 8, 8, 128]]],
            },
        }],
        fonts: vec![Font {
            name: "f".into(),
            digit_cell: Some(8),
            glyphs: vec![
                Glyph {
                    code: 0,
                    images: Vec::new(),
                    advance: 3,
                    cell_offset: None,
                },
                Glyph {
                    code: 0x41,
                    images: vec![GlyphImage {
                        image: 0,
                        palette: 1,
                        rect,
                        x: 1,
                        y: -2,
                    }],
                    advance: 5,
                    cell_offset: Some(1),
                },
            ],
            kerning: vec![Kern {
                left: 0x41,
                right: 0,
                adjust: -1,
            }],
            missing: Some(0),
        }],
        pieces: vec![Piece {
            name: "p".into(),
            image: 0,
            palette: 0,
            rect,
        }],
        dials: vec![Dial {
            full_scale_rpm: 6000,
            image: 0,
            palette: 0,
            rect,
        }],
    }
}

#[test]
fn round_trips_and_answers() {
    let u = sample();
    let b = encode_blocks(&u).unwrap();
    let back: Ui2d = decode_blocks(&b, "ui2d").unwrap();
    assert_eq!(back, u);
    let f = u.font("f").unwrap();
    assert_eq!(f.advance(0x41, 0), 4);
    assert_eq!(f.advance(0x41, 0x41), 5);
    assert_eq!(f.glyph(0x99).map(|g| g.code), Some(0), "missing glyph");
    assert!(u.piece("p").is_some());
}

#[test]
fn refuses_references_outside() {
    let mut u = sample();
    u.pieces[0].palette = 2;
    assert!(decode_blocks::<Ui2d>(&encode_blocks(&u).unwrap(), "ui2d").is_err());
    let mut u = sample();
    u.dials[0].rect.x = 3;
    assert!(decode_blocks::<Ui2d>(&encode_blocks(&u).unwrap(), "ui2d").is_err());
    let mut u = sample();
    u.fonts[0].glyphs.swap(0, 1);
    assert!(decode_blocks::<Ui2d>(&encode_blocks(&u).unwrap(), "ui2d").is_err());
}

/// A menu art record: an RGBA picture and a palette badge sheet, role pieces cropping them.
#[test]
fn menu_art_round_trips() {
    let u = Ui2d {
        id: menu_id("gt9"),
        images: vec![
            Texture {
                name: "page".into(),
                width: 3,
                height: 2,
                mips: false,
                pixels: Pixels::Rgba8((0..24).collect()),
            },
            Texture {
                name: "badges".into(),
                width: 2,
                height: 1,
                mips: false,
                pixels: Pixels::Palette {
                    bits: 8,
                    indices: vec![0, 1],
                    palettes: vec![vec![[0, 0, 0, 0], [200, 10, 10, 255]]],
                },
            },
        ],
        fonts: Vec::new(),
        pieces: vec![
            Piece {
                name: "license.a".into(),
                image: 1,
                palette: 0,
                rect: Rect { x: 1, y: 0, w: 1, h: 1 },
            },
            Piece {
                name: "tile.license_center".into(),
                image: 0,
                palette: 0,
                rect: Rect { x: 0, y: 0, w: 3, h: 2 },
            },
        ],
        dials: Vec::new(),
    };
    assert_eq!(u.id, "gt9-menu");
    let back: Ui2d = decode_blocks(&encode_blocks(&u).unwrap(), "ui2d").unwrap();
    assert_eq!(back, u);
    assert!(u.pieces.iter().all(|p| MENU_ROLES.contains(&p.name.as_str())));
    assert!(is_menu_role("maker.alfa-romeo") && is_menu_role("course.gt2-tahiti_t") && is_menu_role("badge.4wd"));
    assert!(!is_menu_role("maker.") && !is_menu_role("car.GT2") && !is_menu_role("logo.x"));
    let mut roles = MENU_ROLES.to_vec();
    roles.sort_unstable();
    roles.dedup();
    assert_eq!(roles.len(), MENU_ROLES.len(), "roles are unique");
    assert!(MENU_ROLES.iter().all(|r| {
        r.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    }));
}
