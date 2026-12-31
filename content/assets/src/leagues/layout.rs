//! The layout of `assets/leagues/`: what each file is, from its path alone.
//!
//! ```text
//! README.md
//! course-groups.yaml
//! car-tags.yaml
//! <league>/league.yaml
//! <league>/values.yaml          (as needed)
//! <league>/discs.yaml           (as needed)
//! <league>/pages/NN-<page>/page.yaml
//! <league>/pages/NN-<page>/NN-<event>.yaml
//! ```
//!
//! `NN` is two digits and gives the order: of the pages in a league, of the events on a page. A number is in a
//! folder once. Any other file is an error.

use super::{
    DISCS_FILE, FOLDER, GROUPS_FILE, LEAGUE_FILE, LEAGUES, PAGE_FILE, PAGES, README, TAGS_FILE, VALUES_FILE, mark_file,
};
use crate::insert::is_id;

/// A file under the leagues' folder: its path from there, with `/` between the folders, and its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct File {
    pub path: String,
    pub text: String,
}

impl File {
    /// The file as the errors name it.
    pub(crate) fn mark(&self) -> String {
        mark_file(&self.path)
    }
}

/// A page's folder: its `page.yaml` and its events in order, each with its file's name after the number and
/// without `.yaml`.
pub(super) struct PageFolder<'a> {
    pub(super) page: &'a File,
    pub(super) events: Vec<(&'a str, &'a File)>,
}

/// A league's folder: its name, its files and its pages in order.
pub(super) struct LeagueFolder<'a> {
    pub(super) name: &'a str,
    pub(super) league: &'a File,
    pub(super) values: Option<&'a File>,
    pub(super) discs: Option<&'a File>,
    pub(super) pages: Vec<PageFolder<'a>>,
}

/// The leagues' folder: the shared files and the leagues by name.
pub(super) struct Folder<'a> {
    pub(super) groups: &'a File,
    pub(super) tags: &'a File,
    pub(super) leagues: Vec<LeagueFolder<'a>>,
}

/// The number and the name of `name` (`01-cups`: `01` and `cups`). None: no two digits and `-` before a name of
/// lowercase letters, digits and `-`.
pub(crate) fn numbered(name: &str) -> Option<(&str, &str)> {
    let (number, rest) = name.split_at_checked(2)?;
    let rest = rest.strip_prefix('-')?;
    (number.bytes().all(|b| b.is_ascii_digit()) && is_id(rest, false)).then_some((number, rest))
}

/// A page's folder while its files are found.
struct Page<'a> {
    folder: &'a str,
    number: &'a str,
    page: Option<&'a File>,
    events: Vec<(&'a str, &'a str, &'a File)>,
}

/// A league's folder while its files are found.
struct League<'a> {
    name: &'a str,
    files: [Option<&'a File>; 3],
    pages: Vec<Page<'a>>,
}

fn unknown(file: &File, holds: &str) -> String {
    format!("{}: not a file the build knows ({holds})", file.mark())
}

fn no_number(file: &File, name: &str) -> String {
    let rule = "two digits and `-` before a name of lowercase letters, digits and `-`";
    format!("{}: `{name}` has no number ({rule}: 01-, 02-, ...; the number gives the order)", file.mark())
}

fn missing(path: &str) -> String {
    format!("{}: missing", mark_file(path))
}

/// Puts `file`, at `rest` under the pages of `league`, where it belongs.
fn page_file<'a>(league: &mut League<'a>, file: &'a File, rest: &[&'a str]) -> Result<(), String> {
    let &[folder, name] = rest else {
        return Err(unknown(file, &format!("{PAGES}/ holds a folder a page, each with {PAGE_FILE} and its events")));
    };
    let (number, _) = numbered(folder).ok_or_else(|| no_number(file, folder))?;
    let known = league.pages.iter().position(|p| p.folder == folder);
    let k = known.unwrap_or_else(|| {
        league.pages.push(Page { folder, number, page: None, events: Vec::new() });
        league.pages.len() - 1
    });
    if let Some(other) = league.pages.iter().find(|p| p.number == number && p.folder != folder) {
        let twice = format!("the number {number} is {}'s too (a number is in a folder once)", other.folder);
        return Err(format!("{}: {twice}", mark_file(&format!("{}/{PAGES}/{folder}", league.name))));
    }
    let page = &mut league.pages[k];
    if name == PAGE_FILE {
        page.page = Some(file);
        return Ok(());
    }
    let Some(stem) = name.strip_suffix(".yaml") else {
        return Err(unknown(file, &format!("a page's folder holds {PAGE_FILE} and its events, NN-<event>.yaml")));
    };
    let (number, stem) = numbered(stem).ok_or_else(|| no_number(file, name))?;
    if let Some((_, _, other)) = page.events.iter().find(|e| e.0 == number) {
        let other = other.path.rsplit('/').next().unwrap_or_default();
        return Err(format!("{}: the number {number} is {other}'s too (a number is in a folder once)", file.mark()));
    }
    page.events.push((number, stem, file));
    Ok(())
}

/// Sorts `files` into the layout. The pages and the events come in the order of their numbers.
pub(super) fn folder(files: &[File]) -> Result<Folder<'_>, String> {
    let mut sorted: Vec<(Vec<&str>, &File)> = files.iter().map(|f| (f.path.split('/').collect(), f)).collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let (mut groups, mut tags) = (None, None);
    let mut leagues: Vec<League<'_>> = Vec::new();
    let top = format!(
        "{FOLDER}/ holds a folder a league ({}), {GROUPS_FILE}, {TAGS_FILE} and {README}",
        LEAGUES.join(", ")
    );
    let inside = format!("a league's folder holds {LEAGUE_FILE}, {VALUES_FILE}, {DISCS_FILE} and {PAGES}/");
    for (parts, file) in &sorted {
        let file: &File = file;
        match parts[..] {
            [README] => {}
            [GROUPS_FILE] => groups = Some(file),
            [TAGS_FILE] => tags = Some(file),
            [league, ref rest @ ..] if LEAGUES.contains(&league) && !rest.is_empty() => {
                if leagues.last().is_none_or(|l| l.name != league) {
                    leagues.push(League { name: league, files: [None; 3], pages: Vec::new() });
                }
                let Some(l) = leagues.last_mut() else { continue };
                match rest[..] {
                    [LEAGUE_FILE] => l.files[0] = Some(file),
                    [VALUES_FILE] => l.files[1] = Some(file),
                    [DISCS_FILE] => l.files[2] = Some(file),
                    [PAGES, ref rest @ ..] => page_file(l, file, rest)?,
                    _ => return Err(unknown(file, &inside)),
                }
            }
            _ => return Err(unknown(file, &top)),
        }
    }
    let mut all = Vec::new();
    for l in leagues {
        let [league, values, discs] = l.files;
        let league = league.ok_or_else(|| missing(&format!("{}/{LEAGUE_FILE}", l.name)))?;
        let mut pages = Vec::new();
        for p in l.pages {
            let page = p.page.ok_or_else(|| missing(&format!("{}/{PAGES}/{}/{PAGE_FILE}", l.name, p.folder)))?;
            pages.push(PageFolder { page, events: p.events.into_iter().map(|e| (e.1, e.2)).collect() });
        }
        all.push(LeagueFolder { name: l.name, league, values, discs, pages });
    }
    Ok(Folder {
        groups: groups.ok_or_else(|| missing(GROUPS_FILE))?,
        tags: tags.ok_or_else(|| missing(TAGS_FILE))?,
        leagues: all,
    })
}
