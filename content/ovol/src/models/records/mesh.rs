//! v2 meshes: positions as floats or 16-bit quantized, optional normals, texture coordinates and vertex colors,
//! named extra streams, a triangle list with 16- or 32-bit indices, and draw ranges.
//!
//! The variants of [`Positions`], [`Colors`] and [`Indices`] are stored with a `u8` tag in declaration order
//! (0, 1).

use crate::format::codec::Codec;

/// Vertex positions, meters.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum Positions {
    /// Floats.
    F32(#[codec(with = crate::format::codec::block)] Vec<[f32; 3]>),
    /// Quantized: `p = offset + scale * q` per axis.
    Q16 {
        /// The per-axis minimum, meters.
        offset: [f32; 3],
        /// Meters per step, per axis.
        scale: [f32; 3],
        /// The quantized positions.
        #[codec(with = crate::format::codec::block)]
        data: Vec<[u16; 3]>,
    },
}

/// Vertex colors, RGBA.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum Colors {
    /// Bytes, 255 = 1.0 (used when every channel is exact this way).
    U8(#[codec(with = crate::format::codec::block)] Vec<[u8; 4]>),
    /// Floats.
    F32(#[codec(with = crate::format::codec::block)] Vec<[f32; 4]>),
}

/// A triangle list.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum Indices {
    /// 16-bit (at most 65,536 vertices).
    U16(#[codec(with = crate::format::codec::block)] Vec<u16>),
    /// 32-bit.
    U32(#[codec(with = crate::format::codec::block)] Vec<u32>),
}

/// A range of the triangle list drawn with one material.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawRange {
    /// The range's first index in the triangle list.
    pub first: u32,
    /// Indices in the range (a multiple of 3).
    pub count: u32,
    /// The material: an index into the owner's materials.
    pub material: u32,
    /// Added to the material's palette (a GT2 car face drawn with sub-palette `band` of its paint); 0 otherwise.
    pub band: u16,
}

/// A mesh.
#[derive(Codec, Clone, Debug, PartialEq)]
#[codec(check = crate::format::checks::mesh)]
pub struct Mesh {
    /// The source's mesh name.
    pub name: String,
    /// Vertex positions.
    pub positions: Positions,
    /// Vertex normals (GT2's sorted faces keep their sort points here).
    #[codec(with = crate::format::codec::block_opt)]
    pub normals: Option<Vec<[f32; 3]>>,
    /// Texture coordinates.
    #[codec(with = crate::format::codec::block_opt)]
    pub uvs: Option<Vec<[f32; 2]>>,
    /// Vertex colors.
    pub colors: Option<Colors>,
    /// Named per-vertex streams of three floats (a game's per-vertex data with no typed meaning yet).
    pub extra: Vec<(String, Vec<[f32; 3]>)>,
    /// The triangle list.
    pub indices: Indices,
    /// The draw ranges.
    pub ranges: Vec<DrawRange>,
}
