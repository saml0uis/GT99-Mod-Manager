//! v2 textures: stored in a form the GPU can keep. Palette textures (one index image, any number of palettes over
//! it), BC1 / BC4 / BC7 blocks for full-color art, RGBA8 only as a fallback.
//!
//! The variants of [`Pixels`] are stored with a `u8` tag in declaration order (0, 1, 2). [`BcFormat`]'s stored tag
//! is its discriminant (1, 4, 7: the BC number, not the order).

use crate::format::codec::Codec;

/// A block-compression format.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BcFormat {
    Bc1 = 1,
    Bc4 = 4,
    Bc7 = 7,
}

/// A texture's texels.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum Pixels {
    /// An index image and its palettes.
    Palette {
        /// Bits a texel: 4 or 8.
        bits: u8,
        /// The index image: rows of `ceil(width * bits / 8)` bytes, 4-bit texels low nibble first.
        #[codec(with = crate::format::codec::block)]
        indices: Vec<u8>,
        /// The palettes (RGBA8), each the same length (at most `1 << bits`).
        #[codec(with = crate::format::codec::palettes_block)]
        palettes: Vec<Vec<[u8; 4]>>,
    },
    /// 4 x 4 blocks in rows of blocks; width and height padded to 4 by the encoder (edge texels repeated).
    Bc {
        /// BC1, BC4 or BC7.
        format: BcFormat,
        /// The blocks.
        #[codec(with = crate::format::codec::block)]
        blocks: Vec<u8>,
    },
    /// RGBA8 rows (the lossless fallback; GT2 art of more than 256 colors).
    Rgba8(#[codec(with = crate::format::codec::block)] Vec<u8>),
}

/// The content ID of the pictures of the wheels GT2's shops sell (a `TexSet` in a GT2 install's `base.ovf`): one
/// 48 x 48 texture a wheel, named by the wheel's key on the disc (`en004-5s`).
pub const GT2_WHEELS_ID: &str = "gt2-wheels";

/// A texture.
#[derive(Codec, Clone, Debug, PartialEq)]
#[codec(check = crate::format::checks::texture)]
pub struct Texture {
    /// The source's name (a file name, a page): provenance, not a key.
    pub name: String,
    /// Width, texels.
    pub width: u32,
    /// Height, texels.
    pub height: u32,
    /// Mipmaps wanted (made at upload).
    pub mips: bool,
    /// The texels.
    pub pixels: Pixels,
}

/// A reference to a texture of the item's [`TexSet`]: the texture and, for a palette texture, the first palette
/// of the group a material uses (a draw range adds its band).
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TexRef {
    /// The texture: an index into the item's texture set.
    pub texture: u32,
    /// The first palette of the material's group.
    pub palette: u16,
}

/// An item's textures: one entry of kind [`TexSet`](crate::models::container::kind::Kind::TexSet).
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct TexSet {
    /// The item's textures.
    pub textures: Vec<Texture>,
}
