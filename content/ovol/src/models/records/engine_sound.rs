//! A car's engine sound (kind EngineSound;CARSOUND): one sound set of a title, its
//! recordings' tables, and where each recording's bytes are in the title's stored source files. No sample is copied:
//! the bytes stay in the disc parts as the disc has them, and the game decodes them at load (PS ADPCM).
//!
//! * **Keys:** one record per sound set, `<title>-engine-<set>` (`gt2-engine-10014`), in the title volume's
//!   [`FILE`]. A car names its set through `Car.engine_sound` (`SoundRef { part: <this record's ID>, file: 0 }`).
//! * **Banks:** GT1 to GT4 store engine sound as `ENGN` banks (GT2's format: a layer table and PS ADPCM frames).
//!   A set holds the engine bank (GT2's `NNNNN.es`, layer A, the intake) and the exhaust banks by muffler stage
//!   and turbo (GT2's `NNNNN_n0..n3.es`, `_t0..t3.es`; GT3 / GT4's `normal0..3`, `turbo0..3`), each where its title
//!   has one. [`from_engn`] reads a bank's table the way GT2's player reads it.
//! * **Layers** (GT2's `80078B98` pick and `80078A10` crossfade): sorted by rpm; a layer
//!   plays alone while `lo_rpm <= rpm <= hi_rpm`, and between two neighbors both play crossfaded. Its pitch at rpm
//!   is `pitch x rpm / ref_rpm` (4096 = the sample played at 44.1 kHz).
//! * **Effects:** the one-shots a title plays with a car's engine ([`EffectRole`]); GT2's blow-off (the whoosh on a
//!   lift from boost, heard at gear changes) is tone 10 of the race effects bank `sound/se01.ins`,
//!   the same tone for every set; its tarmac
//!   squeal loop is tone 11 of the same bank.

use std::collections::BTreeMap;

use crate::format::codec::Codec;

/// The content file of a title's engine sound records, in the title's volume.
pub const FILE: &str = "sound.ovf";

/// The content ID of title `prefix`'s sound set `set` (`gt2`, 10014 gives `gt2-engine-10014`).
pub fn id(prefix: &str, set: u32) -> String {
    format!("{prefix}-engine-{set:05}")
}

/// Which bank of a set.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum BankRole {
    /// The engine (GT2's layer A, the intake).
    Engine = 0,
    /// The exhaust with the muffler stage 0..3 (GT2's layer B, `_n0..n3`).
    Normal0 = 1,
    Normal1 = 2,
    Normal2 = 3,
    Normal3 = 4,
    /// The exhaust with a turbo kit, muffler stage 0..3 (`_t0..t3`).
    Turbo0 = 5,
    Turbo1 = 6,
    Turbo2 = 7,
    Turbo3 = 8,
}

impl BankRole {
    /// Every role, in GT2's file order (engine, `_n0.._n3`, `_t0.._t3`).
    pub const ALL: [BankRole; 9] = [
        BankRole::Engine,
        BankRole::Normal0,
        BankRole::Normal1,
        BankRole::Normal2,
        BankRole::Normal3,
        BankRole::Turbo0,
        BankRole::Turbo1,
        BankRole::Turbo2,
        BankRole::Turbo3,
    ];

    /// The exhaust bank of GT2's variant number (the muffler stage, + 4 with a turbo kit; GT2's set-up +0x78).
    pub fn exhaust(variant: u8) -> BankRole {
        BankRole::ALL[1 + usize::from(variant.min(7))]
    }
}

/// Where a bank's bytes are: a stored source file.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct BankSource {
    /// The disc part (`Source` entries) holding the bank.
    pub part: String,
    /// The file's number among the part's source entries (the `Source` sub).
    pub file: u32,
    /// Where the bank's file starts in that source file (0: the file is the bank; GT1's banks are entries of an
    /// archive).
    pub offset: u32,
    /// Where the sample data starts, from the bank's start (the bank's header size).
    pub data: u32,
}

/// One recording of a bank: its table row and where its PS ADPCM frames are.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineLayer {
    /// The rpm it was recorded at.
    pub ref_rpm: u16,
    /// The rpm range it plays alone over (GT2: the first from 0, the last to 32767; the ones between points).
    pub lo_rpm: i16,
    pub hi_rpm: i16,
    /// Its level, Q14 (16384 = 1).
    pub volume: i16,
    /// Its pitch at `ref_rpm` (4096 = 44.1 kHz).
    pub pitch: u32,
    /// Its first frame, bytes from the bank's sample data.
    pub offset: u32,
    /// The frame that holds the loop start mark (flag 6), counted from the first frame.
    pub loop_start: u32,
    /// The frames up to and with the loop end mark (flag 3), counted from the first frame.
    pub frames: u32,
}

/// One bank of a set.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct EngineBank {
    pub role: BankRole,
    pub source: BankSource,
    /// Its recordings, sorted by rpm.
    pub layers: Vec<EngineLayer>,
}

/// Which one-shot effect.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum EffectRole {
    /// The turbo's blow-off: played once when the throttle drops from boost (GT2: at each shift of a turbo car).
    BlowOff = 0,
    /// The tire squeal on tarmac: a loop whose level follows the tires' slip.
    Squeal = 1,
}

/// An effect: one PS ADPCM sample in a stored source file, played once or looped.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct EngineEffect {
    pub role: EffectRole,
    /// The bank holding it (`data`: the bank's header size, where its samples start).
    pub source: BankSource,
    /// Its first frame, bytes from the bank's sample data.
    pub offset: u32,
    /// Its frames up to and with the end mark (flag bit 0).
    pub frames: u32,
    /// The frame its loop starts at (None: it plays once).
    pub loop_start: Option<u32>,
    /// Its pitch (4096 = 44.1 kHz).
    pub pitch: u32,
    /// Its level, Q14 (16384 = 1).
    pub volume: i16,
}

/// A title's sound set.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct EngineSound {
    /// The content ID ([`id`]).
    pub id: String,
    /// The title's own set number.
    pub set: u32,
    /// The banks the title has for the set, in [`BankRole`] order.
    pub banks: Vec<EngineBank>,
    /// The one-shot effects the title plays with the set, in [`EffectRole`] order (empty: none).
    pub effects: Vec<EngineEffect>,
}

impl EngineSound {
    /// The bank of `role` (None: the title has none for this set).
    pub fn bank(&self, role: BankRole) -> Option<&EngineBank> {
        self.banks.iter().find(|b| b.role == role)
    }

    /// The effect of `role` (None: the title has none for this set).
    pub fn effect(&self, role: EffectRole) -> Option<&EngineEffect> {
        self.effects.iter().find(|e| e.role == role)
    }
}

/// Tone `tone` of an `INST` bank as an effect: `"INST"`, +0x0C u32 the sample base the
/// tones' starts count from, +0x14 u32 the header size, +0x18 / +0x1C u32 the tone count and offset, 20 bytes a
/// tone: +0 u16 start / 8, +2 s16 level (Q14), +4 u16 root key x 256, +0xC u8 the lowest key. GT2 plays an effect
/// at its lowest key (`8007A43C(key << 8, root)`): pitch `4096 x 2^((key x 256 - root) / 3072)`. `source` names the
/// stored file; its `data` is set to the bank's header size.
pub fn from_inst(b: &[u8], tone: usize, role: EffectRole, source: BankSource) -> Result<EngineEffect, String> {
    if b.len() < 0x28 || &b[..4] != b"INST" {
        return Err("not an INST bank".into());
    }
    let base = u32_at(b, 0x0C)?;
    let header = u32_at(b, 0x14)?;
    let (n, table) = (u32_at(b, 0x18)? as usize, u32_at(b, 0x1C)? as usize);
    if tone >= n {
        return Err(format!("INST: no tone {tone} (of {n})"));
    }
    let o = table + 20 * tone;
    let start = (i16_at(b, o)? as u16 as u32 * 8)
        .checked_sub(base)
        .ok_or("INST: tone before the sample base")?;
    let root = f64::from(i16_at(b, o + 4)? as u16);
    let key = f64::from(*b.get(o + 0xC).ok_or("INST: cut")?);
    let pitch = (4096.0 * ((key * 256.0 - root) / 3072.0).exp2()).round() as u32;
    let data = b.get(header as usize..).ok_or("INST: header past the file")?;
    let (loop_start, frames, repeats) = one_shot(data, start as usize)?;
    Ok(EngineEffect {
        role,
        source: BankSource { data: header, ..source },
        offset: start,
        frames,
        loop_start: repeats.then_some(loop_start),
        pitch: pitch.max(1),
        volume: i16_at(b, o + 2)?,
    })
}

/// A sample's loop start, frames to its end mark and whether the end repeats (flag bit 1).
pub fn one_shot(data: &[u8], offset: usize) -> Result<(u32, u32, bool), String> {
    let (loop_start, n) = frames(data, offset).map_err(|e| format!("INST: {e}"))?;
    let last = data.get(offset + 16 * (n as usize - 1) + 1).copied().unwrap_or(0);
    Ok((loop_start, n, last & 2 != 0))
}

fn u32_at(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4)
        .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
        .ok_or_else(|| format!("ENGN: cut at {o:#x}"))
}

fn i16_at(b: &[u8], o: usize) -> Result<i16, String> {
    b.get(o..o + 2)
        .map(|x| i16::from_le_bytes([x[0], x[1]]))
        .ok_or_else(|| format!("ENGN: cut at {o:#x}"))
}

/// An `ENGN` bank's header size and layers: `"ENGN"`, +0x10 u32 the data's size, +0x14
/// u32 the header's size (where the data starts), +0x18 the layer count (u8 in GT2, u32 in GT3: the same bytes),
/// +0x1C u32 the table's offset, then per layer 16 bytes `{u16 ref_rpm, s16 lo, s16 hi, s16 volume, u32 pitch, u32
/// offset in the data}`. Each layer's frames are walked to its loop start (flag 6) and loop end (flag 3); a layer
/// whose frames have no loop end is an error.
pub fn from_engn(b: &[u8]) -> Result<(u32, Vec<EngineLayer>), String> {
    if b.len() < 0x30 || &b[..4] != b"ENGN" {
        return Err("not an ENGN bank".into());
    }
    let header = u32_at(b, 0x14)?;
    let n = u32_at(b, 0x18)? as usize & 0xFF;
    let table = u32_at(b, 0x1C)? as usize;
    if n == 0 {
        return Err("ENGN: no layers".into());
    }
    let data = b.get(header as usize..).ok_or("ENGN: header past the file")?;
    let mut layers = Vec::with_capacity(n);
    for k in 0..n {
        let o = table + 16 * k;
        let offset = u32_at(b, o + 12)?;
        let (loop_start, frames) = frames(data, offset as usize).map_err(|e| format!("ENGN layer {k}: {e}"))?;
        layers.push(EngineLayer {
            ref_rpm: i16_at(b, o)? as u16,
            lo_rpm: i16_at(b, o + 2)?,
            hi_rpm: i16_at(b, o + 4)?,
            volume: i16_at(b, o + 6)?,
            pitch: u32_at(b, o + 8)?,
            offset,
            loop_start,
            frames,
        });
    }
    Ok((header, layers))
}

/// A sample's loop start frame and its frame count to the loop end (flag bit 0 with bit 1: the SPU's loop end and
/// repeat). With no loop start mark the loop starts at the first frame.
fn frames(data: &[u8], offset: usize) -> Result<(u32, u32), String> {
    let mut loop_start = None;
    let mut k = 0usize;
    loop {
        let Some(&flag) = data.get(offset + 16 * k + 1) else {
            return Err(format!("no loop end before the data's end (offset {offset:#x})"));
        };
        if flag & 4 != 0 && loop_start.is_none() {
            loop_start = Some(k);
        }
        k += 1;
        if flag & 1 != 0 {
            break;
        }
    }
    let n = u32::try_from(k).map_err(|_| "too many frames")?;
    Ok((loop_start.map_or(0, |s| s as u32), n))
}

/// The folders after `sound/`, in [`BankRole`] order.
pub const FOLDERS: [&str; 9] = [
    "engine", "normal0", "normal1", "normal2", "normal3", "turbo0", "turbo1", "turbo2", "turbo3",
];

/// GT3's and GT4's bank names: `...sound/<folder>/<5 digits>` -> (set, role).
pub fn bank_name(name: &str) -> Option<(u32, BankRole)> {
    let i = name.rfind("sound/")?;
    let (folder, id) = name[i + 6..].split_once('/')?;
    if id.len() != 5 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let role = BankRole::ALL[FOLDERS.iter().position(|f| *f == folder)?];
    Some((id.parse().ok()?, role))
}

/// Every set over a disc's parts, for an installer (GT3 and GT4 name their banks by [`bank_name`]): `parts` maps a
/// part name to its files in their `Source` order, `part_id` names a part's content ID, `read` gives a stored file's
/// bytes. A set with an engine bank becomes a record (with the files it names, for its origin); a bank that does
/// not read as `ENGN` (a compressed member) is left out and noted.
pub fn sets(
    parts: &BTreeMap<String, Vec<String>>,
    part_id: &dyn Fn(&str) -> String,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    prefix: &str,
) -> (Vec<(EngineSound, Vec<String>)>, Vec<String>) {
    let mut by_set: BTreeMap<u32, (Vec<EngineBank>, Vec<String>)> = BTreeMap::new();
    let mut notes = Vec::new();
    for (part, names) in parts {
        for (k, name) in names.iter().enumerate() {
            let Some((set, role)) = bank_name(name) else { continue };
            let Some(bytes) = read(name) else {
                notes.push(format!("sound {name}: unreadable"));
                continue;
            };
            match from_engn(&bytes) {
                Ok((data, layers)) => {
                    let e = by_set.entry(set).or_default();
                    e.0.push(EngineBank {
                        role,
                        source: BankSource {
                            part: part_id(part),
                            file: k as u32,
                            offset: 0,
                            data,
                        },
                        layers,
                    });
                    e.1.push(name.clone());
                }
                Err(e) => notes.push(format!("sound {name}: left out: {e}")),
            }
        }
    }
    let mut out = Vec::new();
    for (set, (mut banks, inputs)) in by_set {
        if !banks.iter().any(|b| b.role == BankRole::Engine) {
            notes.push(format!("sound set {set}: no engine bank: left out"));
            continue;
        }
        banks.sort_by_key(|b| b.role);
        out.push((
            EngineSound {
                id: id(prefix, set),
                set,
                banks,
                effects: Vec::new(),
            },
            inputs,
        ));
    }
    (out, notes)
}

#[cfg(test)]
mod tests;
