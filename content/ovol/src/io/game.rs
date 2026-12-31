//! The `game` volume: the game's own files, shipped in `content/game` next to the program. It
//! holds the menu layout as a `Source` entry, the game's own pictures as one `Ui2d` record, and what the
//! installers read from it ([`Decided`], [`decided`]): the `Makers` record (`makers`), the insert facts (`Insert`
//! records `gt2-insert`, `gt3-insert`, `gt4-insert`, `editions-insert`) and the editions' own makers
//! (`editions-makers`), each with its `Origin`. The makers' `Origin`s mark every value (`crate::insert`); the
//! others name the tool and the file. It also holds the leagues and their events ([`Program`], [`program`]): a
//! `League` record a league, an `EventPlan` record an event and one `EventWords` record, each with its `Origin`.
//! It is not a title: it is not in `VolumeName::ALL`, so no OVol root, catalog or installer opens it as one. The
//! game and the installers find it with [`dir`].

use std::io;
use std::path::{Path, PathBuf};

use super::bad;
use super::read::Volume;
use super::write::{Installer, Writer};
use crate::compression::stored;
use crate::format::codec::encode_blocks;
use crate::models::container::file::Contents;
use crate::models::container::header::LEVEL_INSTALL;
use crate::models::container::key::Key;
use crate::models::container::kind::Kind;
use crate::models::container::volume::{LockNote, VolumeName};
use crate::insert::Decided;
use crate::models::records::insert::{self, EDITIONS_ID, EDITIONS_MAKERS_ID, Insert};
use crate::models::records::league::{self, EventPlan, EventWords, League, Program};
use crate::models::records::meta::{MAKERS_ID, Makers};
use crate::models::records::origin::{Input, Origin, Step, Tool};
use crate::models::records::texture::{Pixels, Texture};
use crate::models::records::ui2d::{Piece, Rect, Ui2d};

/// The volume's one content file.
pub const FILE: &str = "game.ovf";
/// The menu layout (JSON text): a `Source` entry.
pub const LAYOUT_ID: &str = "game-layout";
/// The game's own pictures: a `Ui2d` record with a piece a picture, named as the picture's file without its ending.
pub const ART_ID: &str = "game-art";
/// The tool that makes the volume, as its origins name it. The command is `ovol-tools assets` now (content/assets);
/// the name is kept, as it is part of the volume's bytes.
pub const TOOL: &str = "ovol-tools game";
/// Its version.
pub const VERSION: u32 = 1;
/// The variable naming another `game` volume than the one next to the program (a test's, a developer's).
pub const DIR_VAR: &str = "GTL_GAME";
/// The `game` volume next to the program.
pub const BESIDE: &str = "content/game";
/// The titles with insert facts, in the volume's order.
pub const TITLES: [&str; 3] = ["gt2", "gt3", "gt4"];

/// The `game` volume this program uses: the folder [`DIR_VAR`] names, else [`BESIDE`] next to the program.
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os(DIR_VAR).filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    let exe = std::env::current_exe().ok();
    exe.and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from(".")).join(BESIDE)
}

/// A picture to ship: its name (`title-logo`), size and RGBA rows.
#[derive(Clone, Debug)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the volume holds.
#[derive(Clone, Debug)]
pub struct GameFiles {
    pub layout: String,
    pub art: Ui2d,
}

fn key(id: &str, kind: Kind) -> Key {
    Key { id: id.into(), kind: kind.tag(), sub: 0 }
}

/// The files of the shared words, as their `Origin` names them.
pub const WORDS_FILES: [&str; 2] = ["course-groups.yaml", "car-tags.yaml"];

/// Writes the volume under `content` (its folder `game`), the whole of it. The same input gives the same bytes in a new
/// folder. A `program` with no leagues, no plans and no words writes no league records.
pub fn write(
    content: &Path,
    layout: &str,
    pictures: &[Picture],
    decided: &Decided,
    program: &Program,
) -> io::Result<()> {
    let dir = content.join(VolumeName::Game.dir());
    let mut art = Ui2d { id: ART_ID.into(), images: Vec::new(), fonts: Vec::new(), pieces: Vec::new(), dials: Vec::new() };
    for p in pictures {
        let size = |n: u32| u16::try_from(n).map_err(|_| bad(&dir, format!("{}: too big", p.name)));
        if p.rgba.len() as u64 != u64::from(p.width) * u64::from(p.height) * 4 {
            return Err(bad(&dir, format!("{}: not {} x {} RGBA", p.name, p.width, p.height)));
        }
        art.pieces.push(Piece {
            name: p.name.clone(),
            image: art.images.len() as u32,
            palette: 0,
            rect: Rect { x: 0, y: 0, w: size(p.width)?, h: size(p.height)? },
        });
        art.images.push(Texture {
            name: format!("{}.png", p.name),
            width: p.width,
            height: p.height,
            mips: false,
            pixels: Pixels::Rgba8(p.rgba.clone()),
        });
    }
    let origin = |inputs: Vec<String>| Origin {
        made_by: vec![Step { tool: Tool { name: TOOL.into(), version: Some(VERSION) }, settings: Vec::new() }],
        inputs: inputs.into_iter().map(|name| Input { name, sha: None }).collect(),
        ..Origin::default()
    };
    let enc = |e: crate::format::Error| bad(&dir, e);
    let files = pictures.iter().map(|p| format!("{}.png", p.name)).collect();
    let mut records = vec![
        (LAYOUT_ID.to_string(), Kind::Source, layout.as_bytes().to_vec()),
        (LAYOUT_ID.into(), Kind::Origin, encode_blocks(&origin(vec!["gt-menu-v2.json".into()])).map_err(enc)?),
        (ART_ID.into(), Kind::Ui2d, encode_blocks(&art).map_err(enc)?),
        (ART_ID.into(), Kind::Origin, encode_blocks(&origin(files)).map_err(enc)?),
        (MAKERS_ID.into(), Kind::Makers, encode_blocks(&decided.makers).map_err(enc)?),
        (MAKERS_ID.into(), Kind::Origin, encode_blocks(&decided.makers_origin).map_err(enc)?),
        (EDITIONS_MAKERS_ID.into(), Kind::Makers, encode_blocks(&decided.editions_makers).map_err(enc)?),
        (EDITIONS_MAKERS_ID.into(), Kind::Origin, encode_blocks(&decided.editions_makers_origin).map_err(enc)?),
    ];
    if !decided.titles.iter().map(|(t, _)| t.as_str()).eq(TITLES) {
        return Err(bad(&dir, format!("insert facts for {} in that order, no others", TITLES.join(", "))));
    }
    let named = decided.titles.iter().map(|(t, r)| (insert::id(t), r));
    for (id, r) in named.chain([(EDITIONS_ID.to_string(), &decided.editions)]) {
        let file = r.file.rsplit('/').next().unwrap_or(&r.file).to_string();
        records.push((id.clone(), Kind::Insert, encode_blocks(r).map_err(enc)?));
        records.push((id, Kind::Origin, encode_blocks(&origin(vec![file])).map_err(enc)?));
    }
    for l in &program.leagues {
        let id = league::league_id(&l.id);
        records.push((id.clone(), Kind::League, encode_blocks(l).map_err(enc)?));
        records.push((id, Kind::Origin, encode_blocks(&origin(vec![format!("{}.yaml", l.id)])).map_err(enc)?));
    }
    if *program != Program::default() {
        let files = WORDS_FILES.map(str::to_string).to_vec();
        records.push((league::WORDS_ID.into(), Kind::EventWords, encode_blocks(&program.words).map_err(enc)?));
        records.push((league::WORDS_ID.into(), Kind::Origin, encode_blocks(&origin(files)).map_err(enc)?));
    }
    for p in &program.plans {
        let id = &p.event.id;
        let file = format!("{}.yaml", id.strip_prefix(league::EVENT_PREFIX).unwrap_or(id));
        records.push((id.clone(), Kind::EventPlan, encode_blocks(p).map_err(enc)?));
        records.push((id.clone(), Kind::Origin, encode_blocks(&origin(vec![file])).map_err(enc)?));
    }
    let mut c = Contents::new();
    for (id, kind, bytes) in records {
        if c.contains_key(&key(&id, kind)) {
            return Err(bad(&dir, format!("{id}: a second {} record", kind.name())));
        }
        let s = stored(&bytes, kind.version(), LEVEL_INSTALL).map_err(|e| bad(&dir, e))?;
        c.insert(key(&id, kind), s);
    }
    let whole = LockNote { whole: true, ids: Vec::new() };
    let i = Installer::begin(content, VolumeName::Game, Writer::Install, &whole)?;
    i.put(FILE, &c)?;
    i.commit()?;
    Ok(())
}

/// The volume in `dir`, read and checked.
pub fn read(dir: &Path) -> io::Result<GameFiles> {
    if !dir.is_dir() {
        return Err(bad(dir, "missing"));
    }
    let v = Volume::open(dir)?;
    let text = v.unpacked(&key(LAYOUT_ID, Kind::Source)).ok_or_else(|| bad(dir, "no menu layout in it"))??;
    let layout = String::from_utf8(text).map_err(|e| bad(dir, e))?;
    let art = v
        .read_record::<Ui2d>(&key(ART_ID, Kind::Ui2d))
        .ok_or_else(|| bad(dir, "no pictures in it"))?
        .map_err(|e| bad(dir, e))?;
    Ok(GameFiles { layout, art })
}

/// What the installers take from the volume in `dir` ([`Decided`]), read and checked.
pub fn decided(dir: &Path) -> io::Result<Decided> {
    if !dir.is_dir() {
        return Err(bad(dir, "missing (the game's own files, `content/game`)"));
    }
    let v = Volume::open(dir)?;
    fn one<T: crate::models::records::Record>(v: &Volume, dir: &Path, id: &str, kind: Kind) -> io::Result<T> {
        v.read_record::<T>(&key(id, kind))
            .ok_or_else(|| bad(dir, format!("no {id} {} in it", kind.name())))?
            .map_err(|e| bad(dir, format!("{id}: {e}")))
    }
    let mut titles = Vec::new();
    for t in TITLES {
        titles.push((t.to_string(), one::<Insert>(&v, dir, &insert::id(t), Kind::Insert)?));
    }
    Ok(Decided {
        makers: one::<Makers>(&v, dir, MAKERS_ID, Kind::Makers)?,
        makers_origin: one::<Origin>(&v, dir, MAKERS_ID, Kind::Origin)?,
        titles,
        editions: one::<Insert>(&v, dir, EDITIONS_ID, Kind::Insert)?,
        editions_makers: one::<Makers>(&v, dir, EDITIONS_MAKERS_ID, Kind::Makers)?,
        editions_makers_origin: one::<Origin>(&v, dir, EDITIONS_MAKERS_ID, Kind::Origin)?,
    })
}

/// The leagues and their events in the volume in `dir`: the leagues in the order of [`league::LEAGUES`] (one of
/// another name after them, by name), the plans by `event.order`. A volume with none of them gives an empty
/// [`Program`].
pub fn program(dir: &Path) -> io::Result<Program> {
    if !dir.is_dir() {
        return Err(bad(dir, "missing (the game's own files, `content/game`)"));
    }
    let v = Volume::open(dir)?;
    fn all<T: crate::models::records::Record>(v: &Volume, dir: &Path) -> io::Result<Vec<T>> {
        let rows = (0..v.index.len()).map(|i| v.index.row(i)).filter(|r| r.kind == T::KIND.tag());
        rows.map(|r| v.read_record_row::<T>(&r).map_err(|e| bad(dir, format!("{}: {e}", v.index.entry(&r).key.id))))
            .collect()
    }
    let mut leagues = all::<League>(&v, dir)?;
    let place = |l: &League| league::LEAGUES.iter().position(|w| *w == l.id).unwrap_or(league::LEAGUES.len());
    leagues.sort_by(|a, b| (place(a), &a.id).cmp(&(place(b), &b.id)));
    let mut plans = all::<EventPlan>(&v, dir)?;
    plans.sort_by(|a, b| (a.event.order, &a.event.id).cmp(&(b.event.order, &b.event.id)));
    let words = match v.read_record::<EventWords>(&key(league::WORDS_ID, Kind::EventWords)) {
        Some(w) => w.map_err(|e| bad(dir, format!("{}: {e}", league::WORDS_ID)))?,
        None => EventWords::default(),
    };
    Ok(Program { leagues, words, plans })
}

#[cfg(test)]
mod tests;
