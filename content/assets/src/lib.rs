//! The game's own files, built from the repository's `assets/` folder (assets/README.md) into the `game` volume
//! (`ovol::io::game`). One step reads the folder by its subfolders, checks every file and writes the volume; the same
//! input gives the same bytes in a new folder, and the volume is read back before the step says it is done.
//!
//! The folders it knows:
//!
//! * `menu/`: `gt-menu-v2.json`, the menu layout. It must parse as JSON; the volume keeps its text as it is.
//! * `images/`: the game's own pictures, `.png`, 8 bits a channel, RGB or RGBA. Each is named as its file without
//!   `.png`.
//! * `insert/`: the makers and the facts the installers apply, YAML ([`insert`]): the `Makers` and `Insert` records
//!   the installers read from the volume (`ovol::insert::Decided`).
//! * `parts/`: the dealer exclusives, YAML ([`exclusives`]). The file is checked; no record is written from it.
//! * `leagues/`: the leagues and the events planned for them, YAML ([`leagues`]): the `League`, `EventPlan` and
//!   `EventWords` records the game reads from the volume (`ovol::io::game::program`). A league is a folder, and
//!   an event takes its league's and its page's values under its own ([`layers`]). A folder of assets without
//!   `leagues/` builds a volume without those records.
//!
//! `README.md` at the top is documentation and is not built. Any other file or folder is an error, so nothing is
//! left out without a word. The shipped volume is built from the folder alone. Pictures from outside it (a test's)
//! may be given as files: they come first, in the order given, then `images/` by name. Two pictures of one name are an
//! error.
//!
//! The data files are YAML, read by [`yaml`] into typed schemas: strict (unknown fields, duplicate keys, anchors and
//! aliases, tabs in the indentation are errors) with every error naming the file, line and column. Every schema
//! type carries `#[serde(deny_unknown_fields)]`.
//!
//! Public: [`build`] and the `repository*` helpers, [`exclusives`] (the dealer exclusives as read) and
//! [`leagues`] (the part kinds an entry rule may name). `insert`, `layers` and `yaml` are private.

#![forbid(unsafe_code)]

pub mod exclusives;
mod insert;
mod layers;
pub mod leagues;
mod yaml;

use std::io;
use std::path::{Path, PathBuf};

use ovol::insert::Decided;
use ovol::io::game::{self, Picture};
use ovol::models::records::league::Program;

/// The menu layout, under the assets folder.
pub(crate) const LAYOUT: &str = "menu/gt-menu-v2.json";
/// The folders the build knows.
pub(crate) const FOLDERS: [&str; 5] = ["menu", "images", insert::FOLDER, exclusives::FOLDER, leagues::FOLDER];
/// The one file at the top that is not built.
pub(crate) const README: &str = "README.md";

/// What one build wrote: the volume's folder, and each picture's name and size in the volume's order.
#[derive(Clone, Debug)]
pub struct Built {
    pub dir: PathBuf,
    pub pictures: Vec<(String, u32, u32)>,
}

fn bad(path: &Path, what: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{}: {what}", path.display()))
}

/// The folder's entries by name (a name that is not UTF-8 is an error).
fn entries(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| bad(dir, e))? {
        let p = e.map_err(|e| bad(dir, e))?.path();
        let name = p.file_name().and_then(|n| n.to_str()).ok_or_else(|| bad(&p, "a name that is not UTF-8"))?;
        all.push((name.to_string(), p.clone()));
    }
    all.sort();
    Ok(all)
}

/// What the build writes, checked: the layout text, the pictures in the volume's order (`pictures` first as given,
/// then `images/`), the records of `insert/` and those of `leagues/`.
pub(crate) struct Gathered {
    pub layout: String,
    pub pictures: Vec<Picture>,
    pub decided: Decided,
    pub program: Program,
}

/// The repository's own assets folder (for tests that build the `game` volume from it).
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// What the installers take from the repository's own `game` volume, built from [`repository`] into a scratch
/// folder of its own and read back (for tests: the same records a staged game ships).
pub fn repository_decided() -> io::Result<Decided> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("assets-game-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let built = build(&dir, &repository(), &[]).and_then(|b| game::decided(&b.dir));
    let _ = std::fs::remove_dir_all(&dir);
    built
}

/// The leagues and their events as the repository's own `game` volume holds them, built from [`repository`] into
/// a scratch folder of its own and read back (for tests: the same records a staged game ships).
pub fn repository_program() -> io::Result<Program> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("assets-program-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let built = build(&dir, &repository(), &[]).and_then(|b| game::program(&b.dir));
    let _ = std::fs::remove_dir_all(&dir);
    built
}

/// Everything the build writes, read from `assets` and checked.
pub(crate) fn gather(assets: &Path, pictures: &[PathBuf]) -> io::Result<Gathered> {
    let mut layout = None;
    let mut decided = None;
    let mut program = Program::default();
    let mut files: Vec<PathBuf> = pictures.to_vec();
    for (name, p) in entries(assets)? {
        match name.as_str() {
            README if p.is_file() => {}
            "menu" if p.is_dir() => {
                for (n, f) in entries(&p)? {
                    if format!("menu/{n}") != LAYOUT || !f.is_file() {
                        return Err(bad(&f, format!("not a file the build knows (menu/ holds {LAYOUT} only)")));
                    }
                    layout = Some(json(&f)?);
                }
            }
            insert::FOLDER if p.is_dir() => decided = Some(insert::read(&p).map_err(io::Error::other)?),
            exclusives::FOLDER if p.is_dir() => {
                exclusives::read(&p).map_err(io::Error::other)?;
            }
            leagues::FOLDER if p.is_dir() => program = leagues::read(&p).map_err(io::Error::other)?,
            "images" if p.is_dir() => {
                for (_, f) in entries(&p)? {
                    if !f.is_file() || f.extension().and_then(|e| e.to_str()) != Some("png") {
                        return Err(bad(&f, "not a picture (images/ holds .png files only)"));
                    }
                    files.push(f);
                }
            }
            _ => return Err(bad(&p, format!("not a folder the build knows ({}, or {README})", FOLDERS.join(", ")))),
        }
    }
    let layout = layout.ok_or_else(|| bad(&assets.join(LAYOUT), "missing"))?;
    let decided = decided.ok_or_else(|| bad(&assets.join(insert::FOLDER), "missing"))?;
    let mut pics: Vec<Picture> = Vec::new();
    for f in &files {
        let p = png(f).map_err(|e| bad(f, e))?;
        if pics.iter().any(|o| o.name == p.name) {
            return Err(bad(f, format!("a second picture named {}", p.name)));
        }
        pics.push(p);
    }
    Ok(Gathered { layout, pictures: pics, decided, program })
}

/// Builds the `game` volume into `content/game` from `assets` and the extra `pictures`, and reads it back.
pub fn build(content: &Path, assets: &Path, pictures: &[PathBuf]) -> io::Result<Built> {
    let Gathered { layout, pictures: pics, decided, program } = gather(assets, pictures)?;
    game::write(content, &layout, &pics, &decided, &program)?;
    let dir = content.join("game");
    let back = game::read(&dir)?;
    if game::decided(&dir)? != decided {
        return Err(bad(&dir, "the makers or insert facts do not read back as written"));
    }
    if game::program(&dir)? != program {
        return Err(bad(&dir, "the leagues or their events do not read back as written"));
    }
    let size = |p: &Picture| (p.width, p.height);
    let same = back.layout == layout
        && back.art.pieces.len() == pics.len()
        && pics.iter().all(|p| {
            let piece = back.art.piece(&p.name);
            piece.is_some_and(|b| (u32::from(b.rect.w), u32::from(b.rect.h)) == size(p))
        });
    if !same {
        return Err(bad(&dir, "does not read back as written"));
    }
    let pictures = pics.iter().map(|p| (p.name.clone(), p.width, p.height)).collect();
    Ok(Built { dir, pictures })
}

/// A JSON file's text, checked to parse.
fn json(path: &Path) -> io::Result<String> {
    let text = std::fs::read_to_string(path).map_err(|e| bad(path, e))?;
    serde_json::from_str::<serde_json::Value>(&text).map_err(|e| bad(path, e))?;
    Ok(text)
}

/// A PNG (8 bits a channel after the decoder's expand and strip, RGB or RGBA) as RGBA rows, named as its file.
fn png(path: &Path) -> Result<Picture, String> {
    if path.extension().and_then(|e| e.to_str()) != Some("png") {
        return Err("not a .png file".into());
    }
    let name = path.file_stem().and_then(|n| n.to_str()).ok_or("no name")?.to_string();
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut d = png::Decoder::new(std::io::BufReader::new(f));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut b = vec![0; r.output_buffer_size().ok_or("too big")?];
    let i = r.next_frame(&mut b).map_err(|e| e.to_string())?;
    b.truncate(i.buffer_size());
    let rgba = match i.color_type {
        png::ColorType::Rgba => b,
        png::ColorType::Rgb => b.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        other => return Err(format!("color type {other:?}: save it as RGB or RGBA")),
    };
    Ok(Picture { name, width: i.width, height: i.height, rgba })
}

#[cfg(test)]
mod tests;
