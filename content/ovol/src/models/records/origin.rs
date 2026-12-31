//! Where an item came from: one record per item (car, course, a disc install, the game's own tools' courses),
//! read by install, restore and the duplicate check, never by gameplay or menus.

use crate::format::codec::Codec;
use crate::format::sha256;

/// A SHA-256.
pub type Sha = [u8; 32];

/// The tool that made an item's records, and its version. Another version of the same tool makes the item stale.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tool {
    /// The tool (an adapter such as `gt3-ovol`, `gt2-ovol gt2cars`, or one of the game's own tools).
    pub name: String,
    /// Its version (`None`: the tool has none).
    pub version: Option<u32>,
}

/// One input file the records were made from.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Input {
    /// The file as the disc or the tool names it.
    pub name: String,
    /// The SHA-256 of its bytes (`None`: not known; the installers never write it).
    pub sha: Option<Sha>,
}

/// One part of an item for the identity across discs: the part's role and the SHA-256 of its code-free form, so
/// the same car under another code on another disc gives the same hash.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// The role (`spec`, `model.day`, `file cars/day/<code>`, ...).
    pub role: String,
    /// SHA-256 of the part.
    pub sha: Sha,
}

/// A disc that holds the item, and the item's code there.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The disc identity (a serial, `serial#<8 hex>`, `manifest:<sha>`, `layer:<name>`).
    pub disc: String,
    /// The item's code on that disc.
    pub code: String,
}

/// Where an item came from.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// The tools that made it, in the order they ran (usually one).
    pub made_by: Vec<Step>,
    /// The input files, in the tool's order.
    pub inputs: Vec<Input>,
    /// The parts for the identity across discs, sorted by role (cars; empty when the item has none).
    pub parts: Vec<Part>,
    /// Every disc that holds it; the first is the one it was made from.
    pub found_on: Vec<Found>,
}

/// One tool run: the tool and the options it ran with.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// The tool.
    pub tool: Tool,
    /// Its options as (name, value), in the tool's order.
    pub settings: Vec<(String, String)>,
}

impl Origin {
    /// The content hash: SHA-256 over `role<TAB>sha hex<LF>` per part in role order (computed, not
    /// stored). `None` when the item has no parts.
    pub fn content_hash(&self) -> Option<Sha> {
        if self.parts.is_empty() {
            return None;
        }
        let mut s = String::new();
        for p in &self.parts {
            s.push_str(&p.role);
            s.push('\t');
            for b in p.sha {
                s.push_str(&format!("{b:02x}"));
            }
            s.push('\n');
        }
        Some(sha256(s.as_bytes()))
    }
}
