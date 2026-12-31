//! `mod.txt`: a mod's name, tag, game and items, and the hashes Export wrote (the base's identity parts and each
//! file as exported).
//!
//! ```text
//! gtl-mod 1
//! name = Blue Skyline
//! tag = blueskyline
//! game = gt2
//! made-with = <game build>
//! item = car gt2-nr34n
//! # written by Export; Check and Install read them, do not edit
//! base gt2-nr34n spec = <64 hex>
//! file cars/gt2-nr34n/specs.txt = <64 hex>
//! ```

use crate::text::Lines;
use crate::{Fault, Faults, names};

/// The file's name in a mod folder.
pub const FILE: &str = "mod.txt";
/// The first line.
pub(crate) const HEAD: &str = "gtl-mod 1";
/// The longest name (the label shown on a mod's cars and tracks), bytes.
pub const MAX_NAME: usize = 24;
/// The longest tag, bytes.
pub(crate) const MAX_TAG: usize = 16;
/// The games a mod can be for, with the name a player reads.
pub(crate) const GAMES: [(&str, &str); 4] = [
    ("gt1", "Gran Turismo"),
    ("gt2", "Gran Turismo 2"),
    ("gt3", "Gran Turismo 3"),
    ("gt4", "Gran Turismo 4"),
];

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// A car (`cars/<id>/`).
    Car,
    /// A track (`tracks/<id>/`).
    Track,
}

impl ItemKind {
    /// The word in `mod.txt`.
    pub(crate) fn word(self) -> &'static str {
        match self {
            ItemKind::Car => "car",
            ItemKind::Track => "track",
        }
    }

    /// The item's folder inside the mod (`cars/gt2-nr34n`).
    pub fn folder(self, id: &str) -> String {
        match self {
            ItemKind::Car => format!("cars/{id}"),
            ItemKind::Track => format!("tracks/{id}"),
        }
    }
}

/// A parsed `mod.txt`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The label shown on the mod's cars and tracks.
    pub name: String,
    /// The tag: the mod's items are `<base id>~<tag>`.
    pub tag: String,
    /// The game: `gt1` .. `gt4`.
    pub game: String,
    /// The game build that wrote the folder.
    pub made_with: String,
    /// The folder's own mark, 16 hex, made at the first export. Two folders with one tag are told apart by it; a
    /// `mod.txt` without it is refused.
    pub folder_id: String,
    /// The items: what each is and its base's content ID.
    pub items: Vec<(ItemKind, String)>,
    /// How the car's levels of detail are treated (`lods = first`: every level draws level 0). Default: kept.
    pub lods_first: bool,
    /// The base's identity parts as Export saw them: (base id, part, 64 hex).
    pub bases: Vec<(String, String, String)>,
    /// Each file as exported: (path inside the folder, 64 hex).
    pub files: Vec<(String, String)>,
}

/// Whether `s` is a content ID of a game's own item: lowercase letters, digits and `-` (no `~`: an item of a mod).
pub(crate) fn id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Whether `s` is a tag: a lowercase letter, then lowercase letters and digits, at most [`MAX_TAG`].
pub(crate) fn tag_ok(s: &str) -> bool {
    s.len() <= MAX_TAG
        && s.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && !names::reserved(s)
}

/// A tag made from a name: its letters and digits in lowercase, a leading `m` when it would start with a digit.
/// A name that does not fit so (over [`MAX_TAG`], letters that are not ASCII, or none at all) keeps its first 10
/// and gets 6 hex digits of the whole name's hash, so two long names are two tags.
#[cfg(test)]
pub(crate) fn tag_from(name: &str) -> String {
    tag_with(name, "")
}

/// [`tag_from`], with the hash always there and over `more` too (a car's content ID: two mods of one name).
pub(crate) fn tag_of(name: &str, more: &str) -> String {
    tag_with(name, if more.is_empty() { " " } else { more })
}

fn tag_with(name: &str, more: &str) -> String {
    let mut t: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let lost = name.chars().any(|c| c.is_alphanumeric() && !c.is_ascii());
    if t.is_empty() {
        t.push_str("mod");
    }
    if t.as_bytes()[0].is_ascii_digit() {
        t.insert(0, 'm');
    }
    if t.len() > MAX_TAG || lost || t == "mod" || !more.is_empty() || names::reserved(&t) {
        t.truncate(MAX_TAG - 6);
        t.push_str(&crate::sha_hex(format!("{name}\n{more}").as_bytes())[..6]);
    }
    t
}

/// Why `name` cannot be a mod's name (E25), or None.
pub fn name_fault(name: &str) -> Option<String> {
    if name.is_empty() {
        Some("the name is empty. Give the mod a name.".to_string())
    } else if name.len() > MAX_NAME {
        Some(format!("the name '{name}' is too long. The most is {MAX_NAME} letters."))
    } else if name.chars().any(char::is_control) {
        Some("the name has a letter that cannot be shown. Type it again.".to_string())
    } else {
        None
    }
}

fn hex_ok(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The game an item's ID belongs to (`gt2-nr34n`: `gt2`).
pub(crate) fn game_of(id: &str) -> Option<&'static str> {
    GAMES.iter().map(|g| g.0).find(|g| id.strip_prefix(g).is_some_and(|r| r.starts_with('-')))
}

/// The name a player reads for a game.
pub fn game_name(game: &str) -> &'static str {
    GAMES.iter().find(|g| g.0 == game).map(|g| g.1).unwrap_or("this game")
}

impl Manifest {
    /// Parses `mod.txt`. Every problem is listed; with an error among them the manifest is not to be used.
    pub fn parse(text: &str) -> (Manifest, Faults) {
        let mut m = Manifest::default();
        let mut faults = Faults::default();
        let l = Lines::parse(text);
        if l.head != HEAD {
            faults.error(FILE, "this folder is not a mod. Export a car or track first.");
            return (m, faults);
        }
        for (no, text) in &l.stray {
            faults.error(FILE, format!("line {no}: '{}' is not a line of this file. Remove it.", short(text)));
        }
        let mut seen = std::collections::BTreeSet::new();
        for line in &l.lines {
            let no = line.no;
            let value = line.rest.as_str();
            let words: Vec<&str> = line.name.split_whitespace().collect();
            let once = matches!(words.as_slice(), ["name" | "tag" | "game" | "made-with" | "lods" | "id"]);
            if once && !seen.insert(words[0].to_string()) {
                faults.error(FILE, format!("line {no}: '{}' is set twice. Keep one line.", words[0]));
                continue;
            }
            match words.as_slice() {
                ["name"] => m.name = value.to_string(),
                ["tag"] => m.tag = value.to_string(),
                ["game"] => m.game = value.to_string(),
                ["made-with"] => m.made_with = value.to_string(),
                ["id"] if value.len() == 16 && value.bytes().all(|b| b.is_ascii_hexdigit()) => m.folder_id = value.to_string(),
                ["id"] => faults.error(FILE, format!("line {no}: id is 16 hex digits. Put the line back as Export wrote it.")),
                ["lods"] => match value {
                    "first" => m.lods_first = true,
                    "keep" => m.lods_first = false,
                    o => faults.error(FILE, format!("line {no}: lods is 'keep' or 'first', not '{}'.", short(o))),
                },
                ["item"] => {
                    let kind = match value.split_whitespace().collect::<Vec<_>>().as_slice() {
                        ["car", id] => Some((ItemKind::Car, *id)),
                        ["track", id] => Some((ItemKind::Track, *id)),
                        _ => None,
                    };
                    match kind {
                        Some((_, id)) if id.contains('~') => faults.error(
                            FILE,
                            format!(
                                "line {no}: {} belongs to a mod. Cars and tracks of mods cannot be changed yet.",
                                short(id)
                            ),
                        ),
                        Some((k, id)) if id_ok(id) && game_of(id).is_some() => {
                            if m.items.iter().any(|i| i.1 == id) {
                                faults.error(FILE, format!("line {no}: {id} is listed twice. Keep one line."));
                            } else if m.items.len() >= 4096 {
                                faults.error(FILE, "more than 4096 items. Make a second mod.");
                            } else {
                                m.items.push((k, id.to_string()));
                            }
                        }
                        _ => faults.error(
                            FILE,
                            format!("line {no}: an item is 'car' or 'track' and its name, as Export wrote it."),
                        ),
                    }
                }
                ["base", id, part] if id_ok(id) && hex_ok(value) => {
                    m.bases.push((id.to_string(), part.to_string(), value.to_string()));
                }
                ["file", ..] => {
                    // A file's name may hold spaces: everything after the word.
                    let path = line.name["file".len()..].trim();
                    if names::name_ok(path).is_ok() && hex_ok(value) {
                        m.files.push((path.to_string(), value.to_string()));
                    } else {
                        faults.error(FILE, format!("line {no}: this line was changed. Export again."));
                    }
                }
                ["base", ..] => faults.error(FILE, format!("line {no}: this line was changed. Export again.")),
                _ => faults.error(
                    FILE,
                    format!("line {no}: '{}' is not a line of this file. Remove it.", short(&line.name)),
                ),
            }
            if m.bases.len() + m.files.len() > names::MAX_FILES {
                faults.error(FILE, "too many lines. Export again.");
                break;
            }
        }
        if let Some(why) = name_fault(&m.name) {
            faults.error(FILE, why);
        }
        if !tag_ok(&m.tag) {
            faults.error(
                FILE,
                format!(
                    "the tag '{}' cannot be used. A tag is a small letter, then small letters and digits, at most {MAX_TAG}, and not a name Windows keeps for itself (con, nul, aux, prn, com1, lpt1).",
                    short(&m.tag)
                ),
            );
        }
        if !GAMES.iter().any(|g| g.0 == m.game) {
            faults.error(FILE, format!("the game '{}' is not one of gt1, gt2, gt3, gt4.", short(&m.game)));
        } else {
            for (kind, id) in &m.items {
                let of = game_of(id).unwrap_or("");
                if of != m.game {
                    faults.error(
                        FILE,
                        format!(
                            "{id} is a {} {} and this mod is for {}. Make a second mod for it.",
                            game_name(of),
                            kind.word(),
                            game_name(&m.game)
                        ),
                    );
                }
            }
        }
        if m.folder_id.is_empty() && !seen.contains("id") {
            faults.error(FILE, "the id line is missing. Put it back as Export wrote it, or export again.");
        }
        if m.items.is_empty() && !faults.stops() {
            faults.error(FILE, "the mod has no car or track. Export one into it.");
        }
        (m, faults)
    }

    /// The file's text. Parsing it gives this manifest again.
    pub(crate) fn print(&self) -> String {
        let mut s = format!("{HEAD}\nname = {}\ntag = {}\ngame = {}\n", self.name, self.tag, self.game);
        if !self.made_with.is_empty() {
            s.push_str(&format!("made-with = {}\n", self.made_with));
        }
        if self.lods_first {
            s.push_str("lods = first\n");
        }
        for (kind, id) in &self.items {
            s.push_str(&format!("item = {} {id}\n", kind.word()));
        }
        s.push_str("# written by Export; Check and Install read them, do not edit\n");
        if !self.folder_id.is_empty() {
            s.push_str(&format!("id = {}\n", self.folder_id));
        }
        for (id, part, hex) in &self.bases {
            s.push_str(&format!("base {id} {part} = {hex}\n"));
        }
        for (path, hex) in &self.files {
            s.push_str(&format!("file {path} = {hex}\n"));
        }
        s
    }

    /// The hash Export wrote for the file `path`.
    pub(crate) fn file_hash(&self, path: &str) -> Option<&str> {
        self.files.iter().find(|f| f.0 == path).map(|f| f.1.as_str())
    }

    /// The identity parts Export wrote for the base `id`: (part, hex), in file order.
    pub(crate) fn base_parts<'a>(&'a self, id: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.bases
            .iter()
            .filter(move |b| b.0 == id)
            .map(|b| (b.1.as_str(), b.2.as_str()))
    }
}

/// `s` cut to 40 letters for a message, control characters out.
pub(crate) fn short(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).take(40).collect();
    if t.len() < s.len() { format!("{t}...") } else { t }
}

/// A fault for a file a manifest lists and the folder lacks (E4).
pub(crate) fn missing(path: &str) -> Fault {
    Fault::error(path, "the file is missing. Export again to get it back.")
}

#[cfg(test)]
mod tests;
