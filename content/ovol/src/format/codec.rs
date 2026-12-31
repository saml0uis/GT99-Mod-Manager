//! The record codec: little-endian, no schema, fields in a fixed order.
//!
//! * integers little-endian; `i8` / `i64` as their `u8` / `u64` bits; floats as their bits (exact round trips);
//! * `bool` one byte, 0 or 1;
//! * a length is a `u32`; `String` and `Vec<T>` are a length and the items; arrays and tuples are their items;
//! * `Option<T>` a byte (0 none, 1 some) and the value;
//! * records derive [`Codec`] (`ovol-derive`); a whole record without blocks decodes with [`decode_record`];
//! * **raw blocks:** a bulk field marked `#[codec(with = block)]` (or [`block_opt`], [`palettes_block`])
//!   stores only a reference (offset, count) in the metadata; its elements go, little-endian and 16-byte aligned,
//!   into a block area after the metadata ([`encode_blocks`] / [`decode_blocks`]). Reading copies them out with
//!   safe code ([`Plain`]); no per-element decoding of the metadata stream.
//!
//! Decoding never panics: damaged bytes give an [`Error`].

pub use super::Error;
pub use ovol_derive::Codec;

/// A value the codec stores.
pub trait Codec: Sized {
    /// Appends the value's bytes (an error when the format cannot hold it: a length past `u32`).
    fn encode(&self, e: &mut Enc) -> Result<(), Error>;
    /// Reads a value.
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error>;
}

/// Encodes a whole record (an entry's unpacked bytes).
pub fn encode_record<T: Codec>(v: &T) -> Result<Vec<u8>, Error> {
    let mut e = Enc::default();
    v.encode(&mut e)?;
    Ok(e.buf)
}

/// Decodes a whole record (an entry's unpacked bytes); bytes left over are an error.
pub fn decode_record<T: Codec>(b: &[u8], what: &str) -> Result<T, Error> {
    let mut d = Dec::new(b);
    let v = T::decode(&mut d)?;
    if !d.at_end() {
        return Err(Error(format!("{what}: bytes after the end")));
    }
    Ok(v)
}

/// Writes bytes.
#[derive(Default)]
pub struct Enc {
    /// The bytes so far (the metadata).
    pub buf: Vec<u8>,
    /// The raw blocks so far (v2): each starts at a multiple of [`BLOCK_ALIGN`].
    pub blocks: Vec<u8>,
}

impl Enc {
    /// A length: a `u32` (past that is an error).
    pub fn count(&mut self, n: usize) -> Result<(), Error> {
        u32::try_from(n)
            .map_err(|_| Error(format!("a length of {n}, past u32")))?
            .encode(self)
    }
}

/// Reads bytes written by [`Enc`].
pub struct Dec<'a> {
    b: &'a [u8],
    p: usize,
    blocks: &'a [u8],
}

impl<'a> Dec<'a> {
    /// A reader at the start of `b` (no block area).
    pub fn new(b: &'a [u8]) -> Dec<'a> {
        Dec { b, p: 0, blocks: &[] }
    }

    /// A reader of metadata `b` whose block references point into `blocks` (v2).
    pub(crate) fn with_blocks(b: &'a [u8], blocks: &'a [u8]) -> Dec<'a> {
        Dec { b, p: 0, blocks }
    }

    /// Every byte read.
    pub fn at_end(&self) -> bool {
        self.p == self.b.len()
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let e = self
            .p
            .checked_add(n)
            .filter(|&e| e <= self.b.len())
            .ok_or_else(|| Error(format!("truncated at {} (+{n} of {})", self.p, self.b.len())))?;
        let s = &self.b[self.p..e];
        self.p = e;
        Ok(s)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }

    /// A length: never more than 8 x the bytes left (at least 65,536), a cap against a damaged length
    /// asking for gigabytes.
    pub fn count(&mut self) -> Result<usize, Error> {
        let n = u32::decode(self)? as usize;
        if n > self.b.len().saturating_sub(self.p).saturating_mul(8).max(1 << 16) {
            return Err(Error(format!("length {n} past the blob")));
        }
        Ok(n)
    }
}

macro_rules! le {
    ($($t:ty),*) => {$(
        impl Codec for $t {
            fn encode(&self, e: &mut Enc) -> Result<(), Error> {
                e.buf.extend_from_slice(&self.to_le_bytes());
                Ok(())
            }
            fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
                Ok(<$t>::from_le_bytes(d.array()?))
            }
        }
    )*};
}
le!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

impl Codec for bool {
    fn encode(&self, e: &mut Enc) -> Result<(), Error> {
        e.buf.push(u8::from(*self));
        Ok(())
    }
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
        match u8::decode(d)? {
            0 => Ok(false),
            1 => Ok(true),
            x => Err(Error(format!("bool {x}"))),
        }
    }
}

impl Codec for String {
    fn encode(&self, e: &mut Enc) -> Result<(), Error> {
        e.count(self.len())?;
        e.buf.extend_from_slice(self.as_bytes());
        Ok(())
    }
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
        let n = d.count()?;
        String::from_utf8(d.take(n)?.to_vec()).map_err(|_| Error("a string not in UTF-8".into()))
    }
}

impl<T: Codec> Codec for Vec<T> {
    fn encode(&self, e: &mut Enc) -> Result<(), Error> {
        e.count(self.len())?;
        self.iter().try_for_each(|x| x.encode(e))
    }
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
        let n = d.count()?;
        let mut v = Vec::with_capacity(n.min(1 << 20));
        for _ in 0..n {
            v.push(T::decode(d)?);
        }
        Ok(v)
    }
}

impl<T: Codec> Codec for Option<T> {
    fn encode(&self, e: &mut Enc) -> Result<(), Error> {
        match self {
            Some(x) => {
                1u8.encode(e)?;
                x.encode(e)
            }
            None => 0u8.encode(e),
        }
    }
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
        match u8::decode(d)? {
            0 => Ok(None),
            1 => Ok(Some(T::decode(d)?)),
            x => Err(Error(format!("option tag {x}"))),
        }
    }
}

impl<T: Codec, const N: usize> Codec for [T; N] {
    fn encode(&self, e: &mut Enc) -> Result<(), Error> {
        self.iter().try_for_each(|x| x.encode(e))
    }
    fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
        let mut v = Vec::with_capacity(N);
        for _ in 0..N {
            v.push(T::decode(d)?);
        }
        v.try_into().map_err(|_| Error(format!("an array of {N}")))
    }
}

macro_rules! tuple {
    ($($n:ident),*) => {
        impl<$($n: Codec),*> Codec for ($($n,)*) {
            #[allow(non_snake_case)]
            fn encode(&self, e: &mut Enc) -> Result<(), Error> {
                let ($($n,)*) = self;
                $($n.encode(e)?;)*
                Ok(())
            }
            fn decode(d: &mut Dec<'_>) -> Result<Self, Error> {
                Ok(($($n::decode(d)?,)*))
            }
        }
    };
}
tuple!(A, B);
tuple!(A, B, C);

#[cfg(test)]
mod tests;

#[cfg(test)]
mod record_tests;

/// The alignment of each raw block within a record's block area, and of the area itself.
pub(crate) const BLOCK_ALIGN: usize = 16;

/// An element a raw block can hold: a fixed number of little-endian bytes, read and written with safe code.
pub trait Plain: Sized {
    /// Bytes an element.
    const SIZE: usize;
    /// Appends the element's bytes.
    fn put(&self, out: &mut Vec<u8>);
    /// The element in `b` (exactly [`Plain::SIZE`] bytes).
    fn get(b: &[u8]) -> Self;
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Plain for $t {
            const SIZE: usize = std::mem::size_of::<$t>();
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn get(b: &[u8]) -> Self {
                let mut a = [0u8; std::mem::size_of::<$t>()];
                a.copy_from_slice(b);
                <$t>::from_le_bytes(a)
            }
        }
    )*};
}
plain!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

impl<T: Plain, const N: usize> Plain for [T; N] {
    const SIZE: usize = T::SIZE * N;
    fn put(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|x| x.put(out));
    }
    fn get(b: &[u8]) -> Self {
        std::array::from_fn(|i| T::get(&b[i * T::SIZE..(i + 1) * T::SIZE]))
    }
}

/// A slice of plain elements as one raw block: the metadata gets (offset in the block area, element count), the
/// elements go to the block area at the next aligned offset.
pub mod block {
    use super::{BLOCK_ALIGN, Codec, Dec, Enc, Error, Plain};

    /// Writes `v` as a block.
    pub fn encode<T: Plain>(v: &[T], e: &mut Enc) -> Result<(), Error> {
        e.blocks.resize(e.blocks.len().next_multiple_of(BLOCK_ALIGN), 0);
        let off = u32::try_from(e.blocks.len()).map_err(|_| Error("block area past u32".into()))?;
        off.encode(e)?;
        e.count(v.len())?;
        e.blocks.reserve(v.len() * T::SIZE);
        v.iter().for_each(|x| x.put(&mut e.blocks));
        Ok(())
    }

    /// Reads a block: its reference checked against the block area, its elements copied out.
    pub fn decode<T: Plain>(d: &mut Dec<'_>) -> Result<Vec<T>, Error> {
        let off = u32::decode(d)? as usize;
        let n = u32::decode(d)? as usize;
        let len = n
            .checked_mul(T::SIZE)
            .ok_or_else(|| Error("block size overflows".into()))?;
        if !off.is_multiple_of(BLOCK_ALIGN) {
            return Err(Error(format!("block at {off}: not aligned")));
        }
        let b = off
            .checked_add(len)
            .and_then(|end| d.blocks.get(off..end))
            .ok_or_else(|| {
                Error(format!(
                    "block at {off} (+{len}) past the block area ({})",
                    d.blocks.len()
                ))
            })?;
        if T::SIZE == 0 {
            return Ok(Vec::new());
        }
        Ok(b.chunks_exact(T::SIZE).map(T::get).collect())
    }
}

/// An optional block: a byte (0 none, 1 some), then the block's reference.
pub mod block_opt {
    use super::{Codec, Dec, Enc, Error, Plain, block};

    /// Writes `v`.
    pub fn encode<T: Plain>(v: &Option<Vec<T>>, e: &mut Enc) -> Result<(), Error> {
        match v {
            Some(x) => {
                1u8.encode(e)?;
                block::encode(x, e)
            }
            None => 0u8.encode(e),
        }
    }

    /// Reads it.
    pub fn decode<T: Plain>(d: &mut Dec<'_>) -> Result<Option<Vec<T>>, Error> {
        match u8::decode(d)? {
            0 => Ok(None),
            1 => Ok(Some(block::decode(d)?)),
            x => Err(Error(format!("option tag {x}"))),
        }
    }
}

/// Palettes as one block: the palette count and colors per palette in the metadata, every color in the block. Every
/// palette must have the same number of colors (others are refused).
pub mod palettes_block {
    use super::{Codec, Dec, Enc, Error, block};

    /// Writes the palettes.
    pub fn encode(p: &[Vec<[u8; 4]>], e: &mut Enc) -> Result<(), Error> {
        let nc = p.first().map_or(0, Vec::len);
        if p.iter().any(|x| x.len() != nc) {
            return Err(Error("palettes of different lengths".into()));
        }
        e.count(p.len())?;
        e.count(nc)?;
        let all: Vec<[u8; 4]> = p.iter().flatten().copied().collect();
        block::encode(&all, e)
    }

    /// Reads them.
    pub fn decode(d: &mut Dec<'_>) -> Result<Vec<Vec<[u8; 4]>>, Error> {
        let np = u32::decode(d)? as usize;
        let nc = u32::decode(d)? as usize;
        let all: Vec<[u8; 4]> = block::decode(d)?;
        if np.checked_mul(nc) != Some(all.len()) {
            return Err(Error("palette block of the wrong size".into()));
        }
        if nc == 0 {
            return Ok(vec![Vec::new(); np]);
        }
        Ok(all.chunks_exact(nc).map(<[_]>::to_vec).collect())
    }
}

/// A record's bytes: `u32` metadata length, the metadata, zeros to [`BLOCK_ALIGN`], the block area.
pub fn encode_blocks<T: Codec>(v: &T) -> Result<Vec<u8>, Error> {
    let mut e = Enc::default();
    v.encode(&mut e)?;
    let meta = u32::try_from(e.buf.len()).map_err(|_| Error("metadata past u32".into()))?;
    let mut out = Vec::with_capacity(4 + e.buf.len() + BLOCK_ALIGN + e.blocks.len());
    out.extend_from_slice(&meta.to_le_bytes());
    out.extend_from_slice(&e.buf);
    out.resize(out.len().next_multiple_of(BLOCK_ALIGN), 0);
    out.extend_from_slice(&e.blocks);
    Ok(out)
}

/// Reads a v2 record written by [`encode_blocks`]; metadata left over, or padding that is not zero, is an error.
pub fn decode_blocks<T: Codec>(b: &[u8], what: &str) -> Result<T, Error> {
    let meta = b.get(..4).ok_or_else(|| Error(format!("{what}: truncated")))?;
    let n = u32::from_le_bytes([meta[0], meta[1], meta[2], meta[3]]) as usize;
    let end = 4usize
        .checked_add(n)
        .filter(|&e| e <= b.len())
        .ok_or_else(|| Error(format!("{what}: metadata past the end")))?;
    let area = end.next_multiple_of(BLOCK_ALIGN).min(b.len());
    if b[end..area].iter().any(|&x| x != 0) {
        return Err(Error(format!("{what}: padding not zero")));
    }
    let mut d = Dec::with_blocks(&b[4..end], &b[area..]);
    let v = T::decode(&mut d)?;
    if !d.at_end() {
        return Err(Error(format!("{what}: metadata after the end")));
    }
    Ok(v)
}

#[cfg(test)]
mod block_tests;
