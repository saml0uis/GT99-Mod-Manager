//! `assets/leagues/`: the leagues and the events planned for them, read into typed schemas and made into the
//! `game` volume's records ([`Program`]: `League`, `EventPlan` and `EventWords`).
//!
//! The folder ([`layout`] knows each file by its path):
//!
//! * `course-groups.yaml`: `groups`, a map from a group's name to its courses ([`GROUPS`]).
//! * `car-tags.yaml`: `tags`, a list; each entry has `tags` (one car tag, or several for an event that takes all
//!   of them) and `words` (what those cars are called in an event's rules).
//! * `<league>/league.yaml` ([`LEAGUES`]): `id`, `name` and `physics` (one of [`PHYSICS`]).
//! * `<league>/values.yaml`, as needed: fields every event of the league takes unless it writes its own.
//! * `<league>/discs.yaml`, as needed: where the discs' own events go: `licenses` (license levels of
//!   [`LICENSES`]), `events` (each an `id` with at most one `*` and a `reason`) and `kinds` (of [`KINDS`]).
//! * `<league>/pages/NN-<page>/page.yaml`: `name`, the page's tab, and as needed `values`, fields every event of
//!   the page takes.
//! * `<league>/pages/NN-<page>/NN-<event>.yaml`: one event. The fields are listed at [`read`];
//!   assets/leagues/README.md has them with their defaults.
//!
//! The two digits before a page folder's and an event file's name give the order and are part of no name or ID.
//! An event is its league's values, then its page's values, then its own file, merged by [`crate::layers`]; its
//! league and page are the folders it is in.
//!
//! Every file starts with `version: 1`. Checked here, each error with its file and line (for a merged value, the
//! file of the layer that writes it):
//!
//! * a league's folder is named as its `id`; an event's file is named, after its number, as its `id` without
//!   `gtl-event-`;
//! * a page folder and an event file have a number, each number once in a folder;
//! * a page's name is in its league once, an event's ID in the whole folder once;
//! * a license level is in one league only;
//! * the values of every field (see the constants), `min` not above `max`, laps from 1 to [`MOST_LAPS`], minutes
//!   from 1 to [`MOST_MINUTES`], a grid of [`GRIDS`];
//! * a `tags` rule names tags that have words in `car-tags.yaml`, and a `needs: [prize]` event has prize cars.
//!
//! Courses and cars are content IDs of the titles; whether one is installed is the game's business.

use std::collections::BTreeMap;
use std::path::Path;

use ovol::models::records::league::{
    CourseGroup, EVENT_PREFIX, EventWords, League, LeaguePage, Placed, Program, TagWords,
};

use self::layout::{File, LeagueFolder};
use self::plan::{Placing, Planned};
use self::schema::{DiscsFile, GroupsFile, LeagueFile, PageFile, TagsFile};
use crate::insert::Errors;
use crate::layers::{self, Layer, Tree};
use crate::yaml::{self, Spanned};

mod layout;
mod plan;
mod schema;

/// The leagues' folder, under the assets folder.
pub(crate) const FOLDER: &str = "leagues";
/// The course groups, in [`FOLDER`].
pub(crate) const GROUPS_FILE: &str = "course-groups.yaml";
/// The car tags' words, in [`FOLDER`].
pub(crate) const TAGS_FILE: &str = "car-tags.yaml";
/// The documentation of the folder, not built.
pub(crate) const README: &str = "README.md";
/// What a league is, in its folder.
pub(crate) const LEAGUE_FILE: &str = "league.yaml";
/// The fields every event of a league takes, in its folder.
pub(crate) const VALUES_FILE: &str = "values.yaml";
/// The disc events a league holds, in its folder.
pub(crate) const DISCS_FILE: &str = "discs.yaml";
/// The folder of a league's pages, in its folder.
pub(crate) const PAGES: &str = "pages";
/// A page's name and values, in its folder.
pub(crate) const PAGE_FILE: &str = "page.yaml";
/// The schema version these files are written in.
pub(crate) const VERSION: u32 = 1;
/// The fields each event writes itself: no layer under it can give them.
pub(crate) const OWN: [&str; 3] = ["version", "id", "name"];
/// What the errors call a league's `values.yaml` as a layer of an event.
const LEAGUE_VALUES: &str = "the league's values";
/// What the errors call a page's `values` as a layer of an event.
const PAGE_VALUES: &str = "the page's values";

/// The leagues the game has pages for, in the order of the ladder.
pub(crate) const LEAGUES: [&str; 5] = ovol::models::records::league::LEAGUES;
/// The physics levels a league can run on.
pub(crate) const PHYSICS: [&str; 4] = ["classic", "amateur", "professional", "master"];
/// The license levels a league can hold (`none`: events that ask for no license; `r`: GT3's rally license).
pub(crate) const LICENSES: [&str; 9] = ["none", "b", "a", "ic", "ib", "ia", "s", "is", "r"];
/// The kinds of disc event a league can hold whatever their license.
pub(crate) const KINDS: [&str; 1] = ["endurance"];
/// The license levels an event's opponents can have.
pub(crate) const LEVELS: [&str; 6] = ["b", "a", "ic", "ib", "ia", "s"];
/// The course groups the game reads.
pub(crate) const GROUPS: [&str; 2] = ["snow", "wet"];
/// The most laps of a race.
pub(crate) const MOST_LAPS: u32 = 255;
/// The most minutes of a race by the clock: a day.
pub(crate) const MOST_MINUTES: u32 = 1440;
/// The cars on a grid, the player's too.
pub(crate) const GRIDS: std::ops::RangeInclusive<u32> = 2..=6;
/// The longest event ID.
pub(crate) const ID_LENGTH: usize = 48;

/// Entry rule `drivetrain`.
pub(crate) const DRIVETRAINS: [&str; 5] = ["FF", "FR", "MR", "RR", "4WD"];
/// Entry rule `aspiration`.
pub(crate) const ASPIRATIONS: [&str; 3] = ["na", "turbo", "supercharger"];
/// Entry rule `car_kind`.
pub(crate) const CAR_KINDS: [&str; 3] = ["road", "race", "open"];
/// Entry rule `tires`: the tires the car must own.
pub(crate) const TIRES: [&str; 2] = ["dirt", "snow"];
/// Entry rule `tires_max`: the best tires allowed.
pub(crate) const TIRES_MAX: [&str; 2] = ["normal", "sports"];
/// Entry rule `tuning`.
pub(crate) const TUNINGS: [&str; 5] = ["none", "normal", "tuned", "racing_modification", "racing_car"];
/// What wins a prize.
pub(crate) const PRIZE_WHEN: [&str; 2] = ["win", "series_win"];
/// The part kinds an entry rule `parts` can name: the shop's and the graded kinds.
pub const PART_KINDS: [&str; 33] = [
    "asc",
    "brakes",
    "brake_controller",
    "clutch",
    "computer",
    "displacement",
    "engine_balance",
    "flywheel",
    "transmission",
    "intercooler",
    "weight_reduction",
    "lsd",
    "muffler",
    "na_tune",
    "port_polish",
    "driveshaft",
    "racing_modification",
    "suspension",
    "tcs",
    "tires",
    "turbo",
    "air_intake",
    "exhaust_manifold",
    "camshafts",
    "supercharger",
    "final_drive",
    "light_wheels",
    "anti_roll_bars",
    "ballast",
    "wing",
    "underbody",
    "rev_limiter",
    "torque_camshafts",
];
/// The entry rules a `stock` block cannot have: the car as bought has no parts fitted.
pub(crate) const NOT_STOCK: [&str; 4] = ["tires", "tires_max", "tuning", "parts"];


fn version(e: &mut Errors<'_>, v: &Spanned<u32>) {
    if v.value != VERSION {
        e.at(v, format!("version {}: this build reads version {VERSION}", v.value));
    }
}

/// Whether `s` is a content ID of a title's item (`gt2-laguna`, `gt4-r-trialmt`).
fn is_content(s: &str) -> bool {
    let chars = s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    chars && ["gt1-", "gt2-", "gt3-", "gt4-"].iter().any(|t| s.starts_with(t) && s.len() > t.len())
}

/// Whether `s` is a tag or another word of the game's: lowercase letters, digits and `_`.
fn is_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}


/// The shared words of the two files' texts. `names`: the files the errors name.
fn words(names: [&str; 2], groups: &GroupsFile, tags: &TagsFile) -> Result<EventWords, String> {
    let mut e = Errors { file: names[0], layers: None, all: Vec::new() };
    version(&mut e, &groups.version);
    let mut course_groups = Vec::new();
    for (name, courses) in &groups.groups.0 {
        if !GROUPS.contains(&name.as_str()) {
            e.at(courses, format!("group `{name}`: the game reads {} only", GROUPS.join(", ")));
        }
        for c in courses.value.iter().filter(|c| !is_content(&c.value)) {
            e.at(c, format!("{name} `{}`: not a course's content ID", c.value));
        }
        let courses = courses.value.iter().map(|c| c.value.clone()).collect();
        course_groups.push(CourseGroup { name: name.clone(), courses });
    }
    e.done()?;
    let mut e = Errors { file: names[1], layers: None, all: Vec::new() };
    version(&mut e, &tags.version);
    let mut car_tags: Vec<TagWords> = Vec::new();
    for t in &tags.tags {
        if t.tags.value.is_empty() || !t.tags.value.iter().all(|x| is_word(x)) {
            e.at(&t.tags, "tags: one tag or more (lowercase letters, digits, `_`)");
        }
        if car_tags.iter().any(|o| o.tags == t.tags.value) {
            e.at(&t.tags, format!("{} twice", t.tags.value.join(" ")));
        }
        if t.words.value.trim().is_empty() {
            e.at(&t.words, "words: empty");
        }
        car_tags.push(TagWords { tags: t.tags.value.clone(), words: t.words.value.clone() });
    }
    e.done()?;
    Ok(EventWords { course_groups, car_tags })
}

/// A league's record from its `league.yaml`, without pages and disc events. `name` is the file the errors name,
/// `folder` the league's folder.
fn league(name: &str, folder: &str, f: &LeagueFile) -> Result<League, String> {
    let mut e = Errors { file: name, layers: None, all: Vec::new() };
    version(&mut e, &f.version);
    if !LEAGUES.contains(&f.id.value.as_str()) {
        e.at(&f.id, format!("id `{}`: the game has pages for {} only", f.id.value, LEAGUES.join(", ")));
    } else if f.id.value != folder {
        e.at(&f.id, format!("id {}: the folder is named {folder}", f.id.value));
    }
    if f.name.value.trim().is_empty() {
        e.at(&f.name, "name: empty");
    }
    if !PHYSICS.contains(&f.physics.value.as_str()) {
        e.at(&f.physics, format!("physics `{}`: not one of {}", f.physics.value, PHYSICS.join(", ")));
    }
    e.done()?;
    Ok(League {
        id: f.id.value.clone(),
        name: f.name.value.clone(),
        physics: f.physics.value.clone(),
        ..League::default()
    })
}

/// Puts the disc events of a `discs.yaml` into `league`. `name` is the file the errors name.
fn discs(name: &str, f: &DiscsFile, league: &mut League) -> Result<(), String> {
    let mut e = Errors { file: name, layers: None, all: Vec::new() };
    version(&mut e, &f.version);
    for l in &f.licenses {
        if !LICENSES.contains(&l.value.as_str()) {
            e.at(l, format!("license `{}`: not one of {}", l.value, LICENSES.join(", ")));
        }
    }
    for k in &f.kinds {
        if !KINDS.contains(&k.value.as_str()) {
            e.at(k, format!("kind `{}`: not one of {}", k.value, KINDS.join(", ")));
        }
    }
    for p in &f.events {
        let chars = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'*';
        let id = &p.id.value;
        if id.is_empty() || !id.bytes().all(chars) || id.matches('*').count() > 1 || id.starts_with(EVENT_PREFIX) {
            e.at(&p.id, format!("`{id}`: not a disc event's content ID (with at most one `*` for any text)"));
        }
        if p.reason.value.trim().is_empty() {
            e.at(&p.reason, format!("{id}: say why it is not where its license puts it"));
        }
        league.events.push(Placed { pattern: id.clone(), reason: p.reason.value.clone() });
    }
    e.done()?;
    league.licenses = f.licenses.iter().map(|l| l.value.clone()).collect();
    league.kinds = f.kinds.iter().map(|k| k.value.clone()).collect();
    Ok(())
}

/// Checks that the values `tree` (of the file `name`) give none of the fields of [`OWN`].
fn not_own(name: &str, tree: &Tree) -> Result<(), String> {
    let own = OWN.iter().filter_map(|key| tree.find(key).map(|at| (key, at)));
    let all: Vec<String> = own
        .map(|(key, (line, column))| format!("{name}:{line}:{column}: {key}: each event writes its own"))
        .collect();
    if all.is_empty() { Ok(()) } else { Err(all.join("\n")) }
}

/// A league's `values.yaml`: the fields under its events, `version` checked and taken out.
fn league_values(file: &File) -> Result<(String, Tree), String> {
    let name = file.mark();
    let mut tree = layers::tree(&name, &file.text).map_err(|e| e.to_string())?;
    let Some(v) = tree.take("version") else { return Err(format!("{name}:1:1: missing field `version`")) };
    if v.text().and_then(|t| t.parse().ok()) != Some(VERSION) {
        let (line, column, text) = (v.line, v.column, v.text().unwrap_or("this"));
        return Err(format!("{name}:{line}:{column}: version {text}: this build reads version {VERSION}"));
    }
    not_own(&name, &tree)?;
    Ok((name, tree))
}

/// A page's name and its `values` (None: it has none) from its `page.yaml`. `pages` are the league's pages so far.
fn page(file: &File, pages: &[LeaguePage]) -> Result<(String, Option<Tree>), String> {
    let name = file.mark();
    let f: PageFile = yaml::from_str(&name, &file.text).map_err(|e| e.to_string())?;
    let mut e = Errors { file: &name, layers: None, all: Vec::new() };
    version(&mut e, &f.version);
    if f.name.value.trim().is_empty() || f.name.value.trim() != f.name.value {
        e.at(&f.name, "page name: empty, or with spaces around it");
    }
    if pages.iter().any(|o| o.name == f.name.value) {
        e.at(&f.name, format!("page {} twice", f.name.value));
    }
    e.done()?;
    let mut tree = layers::tree(&name, &file.text).map_err(|e| e.to_string())?;
    let values = match tree.take("values").filter(|_| f.values.is_some()) {
        None => None,
        Some(v) => {
            let (line, column) = (v.line, v.column);
            let values = v.into_tree().ok_or(format!("{name}:{line}:{column}: values: a map of event fields"))?;
            not_own(&name, &values)?;
            Some(values)
        }
    };
    Ok((f.name.value, values))
}

/// A league's folder, read: its record, its `discs.yaml` as the errors name it and as written, and its events in
/// the order of its pages.
struct ReadLeague {
    league: League,
    discs: Option<(String, DiscsFile)>,
    planned: Vec<Planned>,
}

/// Reads one league's folder. `words` are the shared ones.
fn league_folder(folder: &LeagueFolder<'_>, words: &EventWords) -> Result<ReadLeague, String> {
    let name = folder.league.mark();
    let f: LeagueFile = yaml::from_str(&name, &folder.league.text).map_err(|e| e.to_string())?;
    let mut league = league(&name, folder.name, &f)?;
    let mut read_discs = None;
    if let Some(file) = folder.discs {
        let name = file.mark();
        let f: DiscsFile = yaml::from_str(&name, &file.text).map_err(|e| e.to_string())?;
        discs(&name, &f, &mut league)?;
        read_discs = Some((name, f));
    }
    let values = folder.values.map(league_values).transpose()?;
    let mut planned = Vec::new();
    for p in &folder.pages {
        let page_file = p.page.mark();
        let (page_name, page_values) = page(p.page, &league.pages)?;
        let mut events = Vec::new();
        for (stem, file) in &p.events {
            let name = file.mark();
            let tree = layers::tree(&name, &file.text).map_err(|e| e.to_string())?;
            let under = values.as_ref().map(|(file, tree)| Layer { file, what: LEAGUE_VALUES, tree });
            let between = page_values.as_ref().map(|tree| Layer { file: &page_file, what: PAGE_VALUES, tree });
            let own = Layer { file: &name, what: "", tree: &tree };
            let all: Vec<Layer<'_>> = under.into_iter().chain(between).chain([own]).collect();
            let placing = Placing { file: &name, stem, league: &league.id, page: &page_name };
            let one = plan::plan(&layers::merge(&all), &placing, words)?;
            events.push(one.plan.event.id.clone());
            planned.push(one);
        }
        league.pages.push(LeaguePage { name: page_name, events });
    }
    Ok(ReadLeague { league, discs: read_discs, planned })
}

/// Compile one in-memory sprint using the same defaults, page, merge, schema and
/// filename checks as a shipped Open League folder. No author-provided league or disc routing.
pub fn open_sprint(
    values: Option<String>,
    page: String,
    stem: &str,
    event: String,
    words: &EventWords,
) -> Result<ovol::models::records::league::EventPlan, String> {
    let file = |path: &str, text| File {
        path: format!("open/{path}"),
        text,
    };
    let league = file(
        "league.yaml",
        include_str!("../../../assets/leagues/open/league.yaml").into(),
    );
    let values = values.map(|text| file("values.yaml", text));
    let page = file("pages/01-sprints/page.yaml", page);
    let event = file(&format!("pages/01-sprints/01-{stem}.yaml"), event);
    let folder = LeagueFolder {
        name: "open",
        league: &league,
        values: values.as_ref(),
        discs: None,
        pages: vec![layout::PageFolder {
            page: &page,
            events: vec![(stem, &event)],
        }],
    };
    let mut read = league_folder(&folder, words)?;
    read.planned
        .pop()
        .map(|p| p.plan)
        .ok_or_else(|| "missing sprint".into())
}

/// Compile standalone retail events. The adapter supplies a strict schema for
/// the optional retail block. Both sets of fields use the native page layering
/// and source locations. The game's own league reader remains unchanged.
pub fn standalone<T: serde::de::DeserializeOwned + Default>(
    files: BTreeMap<String, String>,
    words: &EventWords,
) -> Result<Vec<(ovol::models::records::league::EventPlan, T)>, String> {
    let mut files: Vec<_> = files.into_iter().map(|(path, text)| File { path, text }).collect();
    let split = |file: &str, tree: &mut Tree| -> Result<Option<Tree>, String> {
        tree.take("retail").map(|v| {
            let at = (v.line, v.column);
            v.into_tree().ok_or_else(|| format!("{file}:{}:{}: retail must be a map", at.0, at.1))
        }).transpose()
    };
    let (name, mut defaults) = if let Some(i) = files.iter().position(|f| f.path == PAGE_FILE) {
        let (name, values) = page(&files.remove(i), &[])?;
        (Some(name), values)
    } else {
        if files.len() != 1 { return Err("Choose one YAML file or a folder with page.yaml.".into()); }
        (None, None)
    };
    let extra = defaults.as_mut().map(|t| split(PAGE_FILE,t)).transpose()?.flatten();
    if files.is_empty() { return Err("page.yaml needs at least one numbered event beside it".into()); }
    let mut result = Vec::new();
    let mut last = None;
    for file in &files {
        let path = file.path.as_str();
        let mut tree = layers::tree(path, &file.text).map_err(|e| e.to_string())?;
        let extension = split(path, &mut tree)?;
        let merge = |base: Option<&Tree>, own: Option<&Tree>| {
            let a = base.map(|tree| Layer { file: PAGE_FILE, what: PAGE_VALUES, tree });
            let b = own.map(|tree| Layer { file: path, what: "", tree });
            layers::merge(&a.into_iter().chain(b).collect::<Vec<_>>())
        };
        let options = if extra.is_some() || extension.is_some() {
            merge(extra.as_ref(), extension.as_ref()).read::<T>()?
        } else { T::default() };
        let merged = merge(defaults.as_ref(), Some(&tree));
        let event: schema::EventFile = merged.read()?;
        let stem = if name.is_some() {
            let (number, stem) = path.strip_suffix(".yaml").and_then(layout::numbered)
                .ok_or_else(|| format!("{path}: name events NN-<key>.yaml"))?;
            if last == Some(number) { return Err(format!("{path}: duplicate event number {number}")); }
            last = Some(number);
            stem
        } else { event.id.value.strip_prefix(EVENT_PREFIX).unwrap_or_default() };
        let placing = Placing { file: path, stem, league: "open", page: name.as_ref().unwrap_or(&event.name.value) };
        result.push((plan::plan_grid(&merged, &placing, words, 16)?.plan, options));
    }
    Ok(result)
}

/// Authoring view of already validated standalone files. Use the compiler's
/// layers (including null overrides), never a second interpretation of defaults.
pub fn standalone_values(files: &BTreeMap<String, String>) -> Result<Vec<serde_json::Value>, String> {
    let defaults = files
        .get(PAGE_FILE)
        .map(|text| page(&File { path: PAGE_FILE.into(), text: text.clone() }, &[]))
        .transpose()?
        .and_then(|(_, values)| values);
    let mut rows = Vec::new();
    for (path, text) in files.iter().filter(|(path, _)| path.as_str() != PAGE_FILE) {
        let tree = layers::tree(path, text).map_err(|e| e.to_string())?;
        let mut layers = Vec::new();
        if let Some(base) = &defaults {
            layers.push(Layer { file: PAGE_FILE, what: PAGE_VALUES, tree: base });
        }
        layers.push(Layer { file: path, what: "", tree: &tree });
        rows.push(layers::merge(&layers).read()?);
    }
    Ok(rows)
}

/// The leagues with their events in order. `event.order` counts the events from 0, league by league in the order
/// of [`LEAGUES`], page by page.
fn program(mut leagues: Vec<ReadLeague>, words: EventWords) -> Result<Program, String> {
    let place = |id: &str| LEAGUES.iter().position(|l| *l == id);
    leagues.sort_by_key(|l| place(&l.league.id));
    let mut errors: Vec<String> = Vec::new();
    let mut held: BTreeMap<&str, &str> = BTreeMap::new();
    for l in &leagues {
        let Some((file, f)) = &l.discs else { continue };
        for lic in &f.licenses {
            if let Some(other) = held.insert(lic.value.as_str(), l.league.id.as_str()).filter(|o| *o != l.league.id) {
                let (line, column) = (lic.referenced.line(), lic.referenced.column());
                errors.push(format!("{file}:{line}:{column}: license {} is in league {other} already", lic.value));
            }
        }
    }
    let mut files: BTreeMap<&str, &str> = BTreeMap::new();
    for p in leagues.iter().flat_map(|l| &l.planned) {
        let id = p.plan.event.id.as_str();
        if let Some(other) = files.insert(id, p.file.as_str()) {
            errors.push(format!("{}: id {id}: {other} has this ID already", p.id_at));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let mut program = Program { words, ..Program::default() };
    for l in leagues {
        program.leagues.push(l.league);
        program.plans.extend(l.planned.into_iter().map(|p| p.plan));
    }
    for (n, p) in program.plans.iter_mut().enumerate() {
        p.event.order = n as u32;
    }
    Ok(program)
}

/// The file at `path` under the leagues' folder, as the errors name it
/// (`assets/leagues/open/pages/01-cups/01-open-sunday.yaml`).
pub(crate) fn mark_file(path: &str) -> String {
    format!("assets/{FOLDER}/{path}")
}

/// Every file under `dir`, by path: `under` is `dir`'s own path from the leagues' folder. A `.yaml` file comes
/// with its text.
fn files(dir: &Path, under: &str, all: &mut Vec<File>) -> Result<(), String> {
    for (name, p) in crate::entries(dir).map_err(|e| e.to_string())? {
        let path = if under.is_empty() { name } else { format!("{under}/{name}") };
        if p.is_dir() {
            files(&p, &path, all)?;
        } else {
            let yaml = path.ends_with(".yaml");
            let text = if yaml { std::fs::read_to_string(&p) } else { Ok(String::new()) };
            all.push(File { text: text.map_err(|e| format!("{}: {e}", p.display()))?, path });
        }
    }
    Ok(())
}

/// Reads the folder `assets/leagues` into what the `game` volume holds.
///
/// An event file has `version`, `id`, `name`, `races` and `pays`, and as needed `format` (`single`, `series`,
/// `endurance`; left out: `single`), `entry` and `stock` (the entry rules), `opponents` (`level`, `pace_s`, `grid`,
/// `apart`), `part_tier`, `title_bonus`, `prize` (`cars`, `when`), `needs`, `rivals_not` (`tag`, `courses`),
/// `complete`, `points` and `series` (`same_car`, `tuning_between`, `leave`). A race has `laps` or `minutes`, its
/// `courses` and as needed `stand_in_laps` (a map from a course to its own laps). Every field but those of [`OWN`]
/// may come from the league's or the page's values.
///
/// Every error of a file is listed, each with its line; the first file with errors stops the read.
pub(crate) fn read(dir: &Path) -> Result<Program, String> {
    let mut all = Vec::new();
    files(dir, "", &mut all)?;
    from_files(&all)
}

/// [`read`] from the files' paths and texts.
pub(crate) fn from_files(files: &[File]) -> Result<Program, String> {
    let folder = layout::folder(files)?;
    let names = [folder.groups.mark(), folder.tags.mark()];
    let groups: GroupsFile = yaml::from_str(&names[0], &folder.groups.text).map_err(|e| e.to_string())?;
    let tags: TagsFile = yaml::from_str(&names[1], &folder.tags.text).map_err(|e| e.to_string())?;
    let words = words([&names[0], &names[1]], &groups, &tags)?;
    let mut leagues = Vec::new();
    for l in &folder.leagues {
        leagues.push(league_folder(l, &words)?);
    }
    program(leagues, words)
}

#[cfg(test)]
mod tests;
