//! Accessor data of a `.glb`: the floats and indices an accessor names, read from the binary part with every
//! span checked against the bytes that are there and a limit on how many numbers one file may decode to.

use serde_json::Value;

use super::read::{AGAIN, arr, text, uint};

/// The most numbers all the accessors of one file may decode to (so accessors that name the same bytes again and
/// again cannot take memory without end).
pub(super) const MAX_VALUES: usize = 96 << 20;

/// Reads accessor data of one file.
pub(super) struct Reader<'a> {
    /// The file's JSON part.
    pub(super) j: &'a Value,
    /// The file's binary part.
    pub(super) bin: &'a [u8],
    /// Numbers decoded so far, against [`MAX_VALUES`].
    pub(super) spent: usize,
}

impl Reader<'_> {
    /// The bytes accessor `ai` names: (its bytes from its first element on, stride, count), all inside the file.
    pub(super) fn span(&self, ai: usize, elem: usize, what: &str) -> Result<(&[u8], usize, usize), String> {
        let damaged = || format!("{what}: the file is damaged. {AGAIN}");
        let a = arr(self.j, "accessors").get(ai).ok_or_else(damaged)?;
        if a.get("sparse").is_some() {
            return Err(format!("{what}: stored in a way this game does not read (sparse). {AGAIN}"));
        }
        let count = uint(a, "count").ok_or_else(damaged)?;
        let v = uint(a, "bufferView")
            .and_then(|vi| arr(self.j, "bufferViews").get(vi))
            .ok_or_else(damaged)?;
        if uint(v, "buffer").unwrap_or(0) != 0 {
            return Err(format!("{what}: its data is outside the file. {AGAIN}"));
        }
        let vo = uint(v, "byteOffset").unwrap_or(0);
        let vl = uint(v, "byteLength").ok_or_else(damaged)?;
        let stride = uint(v, "byteStride").unwrap_or(elem);
        let ao = uint(a, "byteOffset").unwrap_or(0);
        let view = vo
            .checked_add(vl)
            .and_then(|end| self.bin.get(vo..end))
            .ok_or_else(|| format!("{what}: the file ends early. {AGAIN}"))?;
        if stride < elem || stride > 4096 {
            return Err(damaged());
        }
        let need = match count {
            0 => 0,
            n => (n - 1)
                .checked_mul(stride)
                .and_then(|x| x.checked_add(elem))
                .and_then(|x| x.checked_add(ao))
                .ok_or_else(damaged)?,
        };
        if need > view.len() {
            return Err(format!("{what}: the file ends early. {AGAIN}"));
        }
        Ok((view.get(ao..).unwrap_or(&[]), stride, count))
    }

    pub(super) fn spend(&mut self, n: usize, what: &str) -> Result<(), String> {
        self.spent = self.spent.saturating_add(n);
        if self.spent > MAX_VALUES {
            return Err(format!("{what}: the file holds more data than a model can have. {AGAIN}"));
        }
        Ok(())
    }

    /// Accessor `ai` as `f32` rows: (numbers, numbers a row, stored as bytes for 0..1).
    pub(super) fn floats(&mut self, ai: usize, what: &str) -> Result<(Vec<f32>, usize, bool), String> {
        let damaged = || format!("{what}: the file is damaged. {AGAIN}");
        let a = arr(self.j, "accessors").get(ai).ok_or_else(damaged)?;
        let comps = match text(a, "type") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return Err(damaged()),
        };
        let ct = uint(a, "componentType").unwrap_or(0);
        let norm = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let size = match ct {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err(damaged()),
        };
        let (bytes, stride, count) = self.span(ai, comps * size, what)?;
        let total = count.checked_mul(comps).ok_or_else(damaged)?;
        let mut out = Vec::new();
        // `span` proved the bytes are there, so this is no more than the file's own size.
        let bytes = bytes.to_vec();
        self.spend(total, what)?;
        out.reserve_exact(total);
        for i in 0..count {
            for k in 0..comps {
                let o = i * stride + k * size;
                let s = bytes.get(o..o + size).ok_or_else(damaged)?;
                let v = match (ct, s) {
                    (5126, [a, b, c, d]) => f32::from_le_bytes([*a, *b, *c, *d]),
                    (5125, [a, b, c, d]) => u32::from_le_bytes([*a, *b, *c, *d]) as f32,
                    (5121, [a]) if norm => f32::from(*a) / 255.0,
                    (5121, [a]) => f32::from(*a),
                    (5120, [a]) if norm => (f32::from(*a as i8) / 127.0).max(-1.0),
                    (5120, [a]) => f32::from(*a as i8),
                    (5123, [a, b]) if norm => f32::from(u16::from_le_bytes([*a, *b])) / 65535.0,
                    (5123, [a, b]) => f32::from(u16::from_le_bytes([*a, *b])),
                    (5122, [a, b]) if norm => (f32::from(i16::from_le_bytes([*a, *b])) / 32767.0).max(-1.0),
                    (5122, [a, b]) => f32::from(i16::from_le_bytes([*a, *b])),
                    _ => return Err(damaged()),
                };
                out.push(v);
            }
        }
        Ok((out, comps, ct == 5121 && norm))
    }

    pub(super) fn indices(&mut self, ai: usize, what: &str) -> Result<Vec<u32>, String> {
        let damaged = || format!("{what}: the file is damaged. {AGAIN}");
        let a = arr(self.j, "accessors").get(ai).ok_or_else(damaged)?;
        let size = match uint(a, "componentType").unwrap_or(0) {
            5121 => 1,
            5123 => 2,
            5125 => 4,
            _ => return Err(damaged()),
        };
        if text(a, "type") != "SCALAR" {
            return Err(damaged());
        }
        let (bytes, stride, count) = self.span(ai, size, what)?;
        let bytes = bytes.to_vec();
        self.spend(count, what)?;
        let mut out = Vec::new();
        out.reserve_exact(count);
        for i in 0..count {
            let s = bytes.get(i * stride..i * stride + size).ok_or_else(damaged)?;
            out.push(match s {
                [a] => u32::from(*a),
                [a, b] => u32::from(u16::from_le_bytes([*a, *b])),
                [a, b, c, d] => u32::from_le_bytes([*a, *b, *c, *d]),
                _ => return Err(damaged()),
            });
        }
        Ok(out)
    }
}
