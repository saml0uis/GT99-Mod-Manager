//! A title's 2D art (kind Ui2d): images with their palettes, sprite fonts, named
//! pieces and tach dials, as the title's own files hold them. The HUD and the menus draw from it; nothing is
//! redrawn.
//!
//! * **Images** are [`Texture`]s, palette ones for PS1 art: a 4- or 8-bit index image and every palette (CLUT) the
//!   title draws it with. A palette color keeps the PS1's transparency facts in its alpha: 0 for the color 0x0000
//!   (the transparent texel), 128 for a color with the STP bit (blended when the sprite is semi-transparent), 255
//!   for every other color.
//! * Everything else points into the images: an image index, a palette index and a rectangle in texels.
//! * **Keys:** a title's own art is one record (`gt2-ui2d`, in its own content file); a course's map is a Ui2d
//!   record under the course's content ID, in the course's file (one image and a `minimap` piece). A course with no
//!   map has no such record: absence is the `None` of the Option rule.
//! * **Menu art**: a title's disc menu pictures are a second Ui2d record of the
//!   title, [`menu_id`] (`gt3-menu`) in [`MENU_FILE`] of the title's volume, so a menu shows them only when that
//!   title is installed. Its pieces are named by role ([`MENU_ROLES`]: `license.a`, `tile.events`, ...); a title
//!   holds the roles it has art for, one piece each. PS1 pictures drawn full screen are stored opaque (palette alpha
//!   255); PS2 art keeps the GS alpha doubled (0x80 is 255), as GT3 and GT4 textures elsewhere.

use crate::format::codec::Codec;

use super::texture::Texture;

/// The content file of a title's menu art record, in the title's volume.
pub const MENU_FILE: &str = "menu.ovf";

/// The content ID of title `prefix`'s menu art record (`gt3` gives `gt3-menu`).
pub fn menu_id(prefix: &str) -> String {
    format!("{prefix}-menu")
}

/// The roles menu art pieces are named by. `license.*`: a license badge; `tile.*`: a picture for the menu
/// tile of that name; `title.logo`: the title's logo; `logo.gt`: the Gran Turismo mark alone (the blue G and red T,
/// no lettering, clear around it); `arcade.panel.*`: a row picture of the title's Arcade Mode menus. A record holds
/// only the roles its title has art for. Pieces named per content item use [`MENU_ROLE_FAMILIES`].
pub(crate) const MENU_ROLES: [&str; 45] = [
    "license.b",
    "license.a",
    "license.ic",
    "license.ib",
    "license.ia",
    "license.s",
    "license.r",
    "tile.license_center",
    "tile.events",
    "tile.mission",
    "tile.endurance",
    "tile.rally",
    "tile.machine_test",
    "tile.mt_400",
    "tile.mt_1000",
    "tile.mt_max",
    "tile.home",
    "tile.garage",
    "tile.dealerships",
    "tile.used_cars",
    "tile.gt_auto",
    "tile.tune_shop",
    "tile.map",
    "tile.replays",
    "tile.run_on_track",
    "title.logo",
    "logo.gt",
    "arcade.panel.single_player",
    "arcade.panel.battle",
    "arcade.panel.bonus_items",
    "arcade.panel.road_race",
    "arcade.panel.rally",
    "arcade.panel.time_trial",
    "arcade.panel.class_s",
    "arcade.panel.class_a",
    "arcade.panel.class_b",
    "arcade.panel.class_c",
    "arcade.panel.rally_car",
    "arcade.panel.easy",
    "arcade.panel.normal",
    "arcade.panel.difficult",
    "arcade.panel.professional",
    "arcade.panel.home_garage",
    "arcade.panel.guest_garage",
    "arcade.panel.load_guest_garage",
];

/// Role families: a prefix then an id. `maker.<maker id>`: a maker's logo (maker id); `badge.<layout>`: a
/// drive layout badge (`ff`, `fr`, `mr`, `rr`, `4wd`); `car.<content id>`: a car's name logo; `course.<content
/// id>`: a course's map picture; `shop.<name>`: GT Auto's art (a category's icon `icon-*`, dark photo `back-*` and
/// photo `photo-*`, a part's drawing `part-<kind>-<stage>`, the icons of stages `stage-<kind>-<stage>`, slots
/// `slot-<kind>` and settings `set-*`, the car drawings `car-*`).
pub(crate) const MENU_ROLE_FAMILIES: [&str; 5] = ["maker.", "badge.", "car.", "course.", "shop."];

/// Whether `name` is a menu art role: one of [`MENU_ROLES`], or a family prefix then an id of lowercase letters,
/// digits, `_` and `-`.
pub fn is_menu_role(name: &str) -> bool {
    if MENU_ROLES.contains(&name) {
        return true;
    }
    MENU_ROLE_FAMILIES.iter().any(|f| {
        name.strip_prefix(f).is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        })
    })
}

/// A rectangle of an image, in texels.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: u16,
    /// Top edge.
    pub y: u16,
    /// Width.
    pub w: u16,
    /// Height.
    pub h: u16,
}

/// A named piece of art: a sprite the layout draws by name (`speed-digit-0`, `place-1`, `minimap`).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Piece {
    /// The name the layout uses (lowercase `a-z 0-9 -`; menu art roles also `.` and `_`).
    pub name: String,
    /// The image: an index into [`Ui2d::images`].
    pub image: u32,
    /// The palette it is drawn with (a palette image; 0 otherwise).
    pub palette: u16,
    /// The texels drawn.
    pub rect: Rect,
}

/// One image of a glyph, placed from the pen: its rectangle's top left is at (pen x + `x`, baseline + `y`).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphImage {
    /// The image: an index into [`Ui2d::images`].
    pub image: u32,
    /// The palette.
    pub palette: u16,
    /// The texels drawn.
    pub rect: Rect,
    /// From the pen to the rectangle's left edge.
    pub x: i32,
    /// From the baseline to the rectangle's top edge (negative: above the baseline).
    pub y: i32,
}

/// A character of a font.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Glyph {
    /// The character code as the title's strings hold it (Latin-1 bytes, or the title's 16-bit codes).
    pub code: u32,
    /// Its images, drawn in order (a letter, then an accent over it); empty for a character that only advances.
    pub images: Vec<GlyphImage>,
    /// The pen's advance after it, before kerning.
    pub advance: i32,
    /// Added to the pen when the glyph is drawn in a fixed cell (tabular digits, clocks); None: the font has no
    /// such offset.
    pub cell_offset: Option<i32>,
}

/// A kerning pair: the advance after `left` changes by `adjust` when `right` follows. `right` 0 is the end of the
/// text (a title whose advances depend on what follows the last character).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kern {
    /// The character drawn.
    pub left: u32,
    /// The character after it (0: the end of the text).
    pub right: u32,
    /// Added to `left`'s advance.
    pub adjust: i32,
}

/// A sprite font.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Font {
    /// The name the layout uses (`race-small`).
    pub name: String,
    /// The width of the fixed digit cell for tabular digits and clocks; None: the font has none.
    pub digit_cell: Option<u16>,
    /// The glyphs, sorted by code, one per code.
    pub glyphs: Vec<Glyph>,
    /// The pairs whose advance differs from the left glyph's own, sorted by (left, right).
    pub kerning: Vec<Kern>,
    /// The glyph drawn for a code the font has no glyph for (an index into `glyphs`); None: nothing is drawn.
    pub missing: Option<u32>,
}

/// A tach dial face for one full scale.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dial {
    /// The scale's top, rpm (6,000 to 18,000 for GT2).
    pub full_scale_rpm: u32,
    /// The image.
    pub image: u32,
    /// The palette it is drawn with.
    pub palette: u16,
    /// The face's texels.
    pub rect: Rect,
}

/// A title's (or a course's) 2D art.
#[derive(Codec, Clone, Debug, PartialEq)]
#[codec(check = crate::format::checks::ui2d)]
pub struct Ui2d {
    /// The content ID it is keyed by (`gt2-ui2d`, or a course's ID for its map).
    pub id: String,
    /// The images.
    pub images: Vec<Texture>,
    /// The sprite fonts.
    pub fonts: Vec<Font>,
    /// The named pieces.
    pub pieces: Vec<Piece>,
    /// The tach dials, by full scale.
    pub dials: Vec<Dial>,
}

impl Ui2d {
    /// The piece named `name`.
    pub fn piece(&self, name: &str) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.name == name)
    }

    /// The font named `name`.
    pub fn font(&self, name: &str) -> Option<&Font> {
        self.fonts.iter().find(|f| f.name == name)
    }
}

impl Font {
    /// The glyph for `code`: its own, else the font's `missing` glyph, else None.
    pub fn glyph(&self, code: u32) -> Option<&Glyph> {
        match self.glyphs.binary_search_by_key(&code, |g| g.code) {
            Ok(i) => self.glyphs.get(i),
            Err(_) => self.missing.and_then(|i| self.glyphs.get(i as usize)),
        }
    }

    /// The pen's advance after `left` when `right` follows (0: the end of the text).
    pub fn advance(&self, left: u32, right: u32) -> i32 {
        let own = self.glyph(left).map_or(0, |g| g.advance);
        let k = self
            .kerning
            .binary_search_by_key(&(left, right), |k| (k.left, k.right))
            .map_or(0, |i| self.kerning[i].adjust);
        own + k
    }
}

#[cfg(test)]
mod tests;
