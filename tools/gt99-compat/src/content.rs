//! Resolve this installation's sprint dependencies. Never rebuild a broken
//! index by scanning, or treat a catalogue entry as proof of a usable course.
use super::{Result, guard, read, verify};
use event_pack::hex;
use ovol::compression::{header, unpack};
use ovol::format::{IndexBuf, sha256};
use ovol::io::{ContentFile, InstallState, install_state};
use ovol::models::container::{key::Key, kind::Kind};
use ovol::models::records::{
    Record,
    catalog::{CATALOG_FILE, CATALOG_ID, Catalog, CourseLayout},
    course::{Course, Ground, Physics},
    race_lines::RaceLines,
};
use serde_json::json;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::OnceLock,
};

struct Title {
    dir: PathBuf,
    game: &'static str,
    index: IndexBuf,
    digest: String,
    catalog: Catalog,
}

pub struct Route {
    pub index: String,
    pub hash: String,
    pub name: String,
}

fn ready(dir: &Path) -> Result<()> {
    for path in ["install.lock", "install.note"] {
        guard(&dir.join(path))?;
    }
    match install_state(dir)? {
        InstallState::Idle => Ok(()),
        InstallState::Installing(_) => Err("Finish installing this title, then refresh.".into()),
        InstallState::Incomplete(_) => Err("The installation was interrupted. Repair it in GT99.".into()),
    }
}

fn decoded(file: &ContentFile, kind: Kind, id: &str) -> Result<(u32, Vec<u8>)> {
    let key = Key {
        id: id.to_owned(),
        kind: kind.tag(),
        sub: 0,
    };
    let entry = file
        .info
        .entries
        .iter()
        .find(|e| e.key == key)
        .ok_or_else(|| format!("Missing {} record for {id}.", kind.name()))?;
    let data = file.read(entry)?;
    if entry.unpacked > 64 << 20 || header(&data)?.unpacked as u64 != entry.unpacked {
        return Err(format!("Invalid record size for {id}.").into());
    }
    let payload = unpack(&data)?;
    if sha256(&payload) != entry.sha_unpacked {
        return Err(format!("Damaged {id} record.").into());
    }
    Ok((entry.kind_version, payload))
}

fn decode<T: Record>(file: &ContentFile, id: &str) -> Result<T> {
    let (version, payload) = decoded(file, T::KIND, id)?;
    Ok(T::decode_version(version, &payload)?)
}

impl Title {
    fn load(dir: PathBuf, game: &'static str) -> Result<Self> {
        ready(&dir)?;
        let raw = read(&dir.join("index.ovi"), 64 << 20)
            .map_err(|e| format!("Install or repair this title and refresh. {e}"))?;
        let digest = hex(&raw);
        let index =
            IndexBuf::parse(raw).map_err(|e| format!("Invalid title index. Repair the title and refresh. {e}"))?;
        let files = index.files();
        if !(1..=100_000).contains(&files.len())
            || files.iter().map(|f| &f.path).collect::<BTreeSet<_>>().len() != files.len()
        {
            return Err("Invalid title file list or duplicate paths. Repair the title in the game.".into());
        }
        let mut title = Self {
            dir,
            game,
            index,
            digest,
            catalog: Catalog::default(),
        };
        // Same base files as GT99LAB Player's Index() for this installation.
        for (name, kind) in [
            ("career.ovf", Kind::Event),
            ("menu.ovf", Kind::Ui2d),
            ("classic.ovf", Kind::Gt2Classic),
            ("base.ovf", Kind::UsedLots),
        ] {
            if game != "gt2"
                && matches!(name, "classic.ovf" | "base.ovf")
                && !title.index.files().iter().any(|f| f.path == name)
            {
                continue;
            }
            title.checked_file(name, kind)?;
        }
        let (file, _) = title.checked_file(CATALOG_FILE, Kind::Catalog)?;
        title.catalog = decode(&file, CATALOG_ID)?;
        if title.catalog.cars.is_empty() || title.catalog.courses.is_empty() {
            return Err("The catalogue is empty. Finish importing the game.".into());
        }
        Ok(title)
    }

    fn checked_file(&self, name: &str, expected: Kind) -> Result<(ContentFile, String)> {
        let (number, row) = self
            .index
            .files()
            .iter()
            .enumerate()
            .find(|(_, f)| f.path == name)
            .ok_or_else(|| format!("Missing title dependency {name}. Check the installed edition."))?;
        let path = self.dir.join(name);
        let data = read(&path, 256 << 20)
            .map_err(|e| format!("Missing or unreadable title file {name}. Repair the title. {e}"))?;
        if data.len() as u64 != row.size || sha256(&data) != row.sha256 {
            return Err(
                format!("The file {name} does not match the installed index. Repair the title and refresh.").into(),
            );
        }
        let file = ContentFile::open(&path)?;
        if row.generation != file.info.header.generation
            || row.size != file.info.size
            || !file.info.entries.iter().any(|e| e.key.kind == expected.tag())
        {
            return Err(format!("Incomplete or incompatible title file {name}.").into());
        }
        // OVOLIDX2 rows must point at the very records checked in this OVF.
        let mut count = 0;
        for i in 0..self.index.len() {
            let r = self.index.row(i);
            if r.file as usize != number {
                continue;
            }
            let entry = self.index.entry(&r);
            if file.info.entries.get(count) != Some(&entry)
                || Kind::from_tag(r.kind).is_none_or(|kind| kind.version() != r.kind_version)
            {
                return Err(format!("Index or record version mismatch in {name} for {}.", entry.key.id).into());
            }
            count += 1;
        }
        if count != file.info.entries.len() {
            return Err(format!("Incomplete title index for {name}.").into());
        }
        let digest = row.sha256.iter().map(|v| format!("{v:02x}")).collect();
        Ok((file, digest))
    }

    fn route(&self, id: &str) -> Result<Route> {
        let mut matches = self.catalog.courses.iter().filter(|line| line.id == id);
        let line = matches
            .next()
            .ok_or_else(|| format!("This installation has no course {id}. No substitute was selected."))?;
        if matches.next().is_some() || matches!(line.layout, Some(CourseLayout::PointToPoint | CourseLayout::Test)) {
            return Err(format!("Course {id} is ambiguous or unsuitable for a circuit sprint.").into());
        }
        let (file, hash) = self.checked_file(&format!("courses/{id}.ovf"), Kind::Course)?;
        let course: Course = decode(&file, id)?;
        let physics: Physics = decode(&file, id)?;
        let has = |kind: Kind| {
            file.info
                .entries
                .iter()
                .any(|e| e.key.id == id && e.key.kind == kind.tag() && e.key.sub == 0)
        };
        if course.id != id
            || physics.id != id
            || (self.game == "gt2" && !has(Kind::Gt2Classic))
            || !has(Kind::TexSet)
            || course.cells.is_empty()
            || file
                .info
                .entries
                .iter()
                .filter(|e| e.key.id == id && e.key.kind == Kind::Cell.tag())
                .count()
                != course.cells.len()
            || !physics.length_m.is_finite()
            || physics.length_m <= 0.
            || physics.road_tris.is_empty()
            || physics.timing.is_empty()
        {
            return Err(format!("Course {id} has incomplete circuit or physics data. Choose another circuit.").into());
        }
        // present::fill_grid repeats the stored rows up to 16 places. A small
        // starting grid alone does not imply a two-car race. Require evidence
        // for the actual direction, excluding single-start tests and stages.
        let slots = physics.grid.len();
        if slots < 6 {
            if slots < 2
                || !matches!(line.layout, Some(CourseLayout::Circuit | CourseLayout::Oval))
                || line.surface != Some(Ground::Tarmac)
            {
                return Err(format!("{id} has {slots} starts. A short grid needs a closed tarmac circuit with at least two starts.").into());
            }
            // The installed lines include the repairs made during import.
            if !has(Kind::RaceLines) {
                return Err(format!("{id} lacks verified racing lines for an extended grid.").into());
            }
            let lines: RaceLines = decode(&file, id)?;
            if !lines.opponents || lines.length <= 0 || !lines.lines.iter().any(|l| l.kind == 6 && l.nodes.len() > 1) {
                return Err(format!("{id} has no usable opponent racing line in this direction.").into());
            }
        } else if !physics.ai_lines.iter().any(|l| l.kind == 6 && l.nodes.len() > 1) {
            return Err(format!("{id} lacks a racing line for a multi-car event.").into());
        }
        let name = line
            .names
            .iter()
            .find(|(lang, _)| lang == "en-US")
            .or_else(|| line.names.first())
            .map(|(_, name)| name.as_str())
            .filter(|n| !n.is_empty() && n.len() <= 100 && !n.chars().any(char::is_control))
            .unwrap_or(id);
        ready(&self.dir)?;
        Ok(Route {
            index: self.digest.clone(),
            hash,
            name: name.into(),
        })
    }
}

pub fn resolve(root: &Path, id: &str) -> Result<Route> {
    title(root, id)?.route(id)
}
pub fn car(root: &Path, id: &str) -> Result<(String, String)> {
    let title = title(root, id)?;
    let mut matches = title.catalog.cars.iter().filter(|c| c.id == id);
    let line = matches
        .next()
        .ok_or_else(|| format!("Missing car {id} in the installed catalogue."))?;
    if line.description.variant_of.is_some() {
        return Err(format!("{id} is a body variant. Select a complete car in Find IDs.").into());
    }
    if matches.next().is_some()
        || ![line.power_w, line.mass_kg]
            .iter()
            .all(|v| v.is_some_and(|x| x.is_finite() && x > 0.))
    {
        return Err(format!("Ambiguous car or incomplete specifications for {id}.").into());
    }
    let (file, hash) = title.checked_file(&format!("cars/{id}.ovf"), Kind::Car)?;
    let car: ovol::models::records::car::Car = decode(&file, id)?;
    if car.id != id || car.rows.is_empty() {
        return Err(format!("{id} is not a verified driveable car.").into());
    }
    ready(&title.dir)?;
    Ok((title.digest.clone(), hash))
}

const GAMES: [&str; 4] = ["gt1", "gt2", "gt3", "gt4"];

fn parts(id: &str) -> Result<&str> {
    let (game, key) = id.split_once('-').ok_or("Expected a game-prefixed content ID.")?;
    if !(1..=90).contains(&key.len())
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(format!("Unsupported retail content ID {id}.").into());
    }
    Ok(game)
}

fn title(root: &Path, id: &str) -> Result<&'static Title> {
    by_game(root, parts(id)?).map_err(|e| format!("{id} requires {e}").into())
}

pub fn career(root: &Path) -> Result<&'static str> {
    Ok(&by_game(root, "gt2")
        .map_err(|e| format!("Retail career events require {e}"))?
        .digest)
}

fn by_game(root: &Path, game: &str) -> Result<&'static Title> {
    // One CLI process per scan or action. Never reuse a scan on enable.
    static VERIFIED: [OnceLock<Title>; 4] = [const { OnceLock::new() }; 4];
    static SHARED: OnceLock<PathBuf> = OnceLock::new();
    let i = GAMES
        .iter()
        .position(|&g| g == game)
        .ok_or_else(|| format!("Unknown game {game}."))?;
    let verified = &VERIFIED[i];
    let dir = root.join("content").join(game).join(game);
    if SHARED.get().is_none() {
        verify(
            &root.join("content/game/game.ovf"),
            "09912d22264c949dd9801c25cc0bfc4dd7844f618febcae572aea674bd5cea55",
        )?;
        verify(
            &root.join("content/game/index.ovi"),
            "7220a4f50d1b3b964e5f4ca136caf1e86f6274c15afcbbcbd6c2c2e9a08df1fd",
        )?;
        let _ = SHARED.set(root.to_owned());
    }
    if SHARED.get().map(PathBuf::as_path) != Some(root) {
        return Err("Game folder changed. Refresh.".into());
    }
    if verified.get().is_none() {
        let _ = verified.set(Title::load(dir.clone(), GAMES[i]).map_err(|e| format!("{}. {e}", game.to_uppercase()))?);
    }
    let title = verified
        .get()
        .filter(|t| t.dir == dir)
        .ok_or("Game folder changed. Refresh.")?;
    Ok(title)
}

// Browse installed metadata only. Avoid extracting everything or implying that
// every catalogued layout has a grid. The compiler checks the selected OVFs.
pub fn inventory(root: &Path) -> Result<()> {
    let mut rows = Vec::new();
    let mut issues = Vec::new();
    let label = |names: &[(String, String)]| {
        names
            .iter()
            .find(|(lang, _)| lang == "en-US")
            .or_else(|| names.first())
            .map(|(_, name)| name)
            .filter(|s| s.len() <= 160 && !s.chars().any(char::is_control))
            .cloned()
            .unwrap_or_default()
    };
    for game in GAMES {
        let path = root.join("content").join(game).join(game).join("index.ovi");
        if !path.try_exists()? {
            continue;
        }
        let title = match by_game(root, game) {
            Ok(t) => t,
            Err(e) => {
                issues.push(e.to_string());
                continue;
            }
        };
        let records = title
            .index
            .files()
            .iter()
            .map(|f| f.path.as_str())
            .collect::<BTreeSet<_>>();
        let mut push = |kind: &str, id: &str, name: String| {
            if parts(id).is_ok_and(|g| g == game) && records.contains(format!("{kind}/{id}.ovf").as_str()) {
                rows.push(json!({"id":id,"name":name,"kind":kind}));
            }
        };
        for line in &title.catalog.courses {
            if !matches!(line.layout, Some(CourseLayout::PointToPoint | CourseLayout::Test)) {
                let mut name = label(&line.names);
                if let Some(m) = line.length_m.filter(|m| m.is_finite() && *m > 0.) {
                    name.push_str(&format!(" · {m:.0} m"));
                }
                if let Some(layout) = line.layout.as_ref() {
                    name.push_str(&format!(" · {layout:?}"));
                }
                if let Some(surface) = line.surface.as_ref() {
                    name.push_str(&format!(" · {surface:?}"));
                }
                if line.reverse_of.is_some() {
                    name.push_str(" · Reverse");
                }
                push("courses", &line.id, name);
            }
        }
        for line in &title.catalog.cars {
            let d = &line.description;
            if d.variant_of.is_none()
                && [line.power_w, line.mass_kg]
                    .iter()
                    .all(|v| v.is_some_and(|x| x.is_finite() && x > 0.))
            {
                let mut name = label(&d.names);
                if let Ok(db) = super::measurements::db()
                    && let Some(m) = db.models.get(&line.id)
                {
                    name.push_str(&format!(
                        "    /  {}  {}{}",
                        m.class,
                        m.style,
                        if m.body.is_some() { "  ·  RM" } else { "" }
                    ));
                }
                push("cars", &line.id, name);
            }
        }
        if rows.len() > 15000 {
            return Err("Catalogue too large for the ID browser.".into());
        }
    }
    println!("{}", json!({"rows":rows,"issues":issues}));
    Ok(())
}

/// Same identity as Event Studio inventory.signature. Localised display names
/// and external mesh/texture blocks are deliberately outside the tuning key.
pub struct FitSource {
    pub hash: String,
    pub index: String,
    pub signature: String,
    pub paints: Vec<u8>,
}

pub fn measured_source(root: &Path, id: &str, base: Option<&str>) -> Result<FitSource> {
    use ovol::format::codec::encode_record;
    use ovol::models::records::car::Car;
    let t = title(root, id)?;
    let line = t
        .catalog
        .cars
        .iter()
        .find(|l| l.id == id)
        .ok_or_else(|| format!("Missing {id}"))?;
    let d = &line.description;
    if base.is_some_and(|b| d.variant_of.as_deref() != Some(b) || d.kind.map(|v| v as u8) != Some(1)) {
        return Err(format!("{id} is not the installed conversion of {base:?}.").into());
    }
    let (file, hash) = t.checked_file(&format!("cars/{id}.ovf"), Kind::Car)?;
    let (version, data) = decoded(&file, Kind::Car, id)?;
    let car = Car::decode_version(version, &data)?;
    if car.id != id || car.description != *d {
        return Err(format!("{id} definition and catalogue disagree.").into());
    }
    let offset = 4 + encode_record(&car.id)?.len() + encode_record(&car.description)?.len();
    let end = 4 + u32::from_le_bytes(data[..4].try_into()?) as usize;
    let physics = data
        .get(offset..end)
        .filter(|v| !v.is_empty())
        .ok_or("Invalid car metadata length")?;
    let key = json!([
        id,
        [
            d.maker,
            d.year,
            d.price,
            d.kind.map(|v| v as u8),
            d.variant_of,
            d.label,
            d.engine_name
        ],
        [
            line.power_w,
            line.torque_nm,
            line.mass_kg,
            line.length_m,
            line.displacement_cc
        ],
        [
            line.layout.map(|v| v as u8),
            line.source.edition_of,
            line.source.region.map(|v| v as u8)
        ],
        hex(physics)
    ]);
    // Python's ensure_ascii form is used for the original measurement keys.
    let canonical = serde_json::to_string(&key)?
        .encode_utf16()
        .map(|c| {
            if c < 127 {
                (c as u8 as char).to_string()
            } else {
                format!("\\u{c:04x}")
            }
        })
        .collect::<String>();
    let signature = hex(canonical.as_bytes());
    let mut paints = Vec::new();
    for (i, p) in car.visual.paints.iter().enumerate() {
        if i >= 32
            || p.variant != i as u32 + 1
            || (t.game == "gt2" && (p.code.len() != 1 || !(32..=126).contains(&p.code.as_bytes()[0])))
        {
            paints.clear();
            break;
        }
        let code = if t.game == "gt2" { p.code.as_bytes()[0] } else { i as u8 };
        if paints.contains(&code) {
            paints.clear();
            break;
        }
        paints.push(code);
    }
    Ok(FitSource {
        hash,
        index: t.digest.clone(),
        signature,
        paints,
    })
}

pub fn classic(root: &Path) -> Result<String> {
    let t = by_game(root, "gt2")?;
    static DIGEST: OnceLock<String> = OnceLock::new();
    if let Some(s) = DIGEST.get() {
        return Ok(s.clone());
    }
    let (file, _) = t.checked_file("classic.ovf", Kind::Gt2Classic)?;
    let mut records = json!({});
    for id in ["gt2-classic", "gt2-classic-cars"] {
        records[id] = json!(hex(&decoded(&file, Kind::Gt2Classic, id)?.1));
    }
    Ok(DIGEST
        .get_or_init(|| hex(&serde_json::to_vec(&records).expect("string digest map")))
        .clone())
}

pub fn classes(root: &Path, game: &str) -> Result<std::collections::BTreeMap<String, u8>> {
    let t = by_game(root, game)?;
    let mut result = std::collections::BTreeMap::new();
    for c in &t.catalog.cars {
        if c.description.variant_of.is_none()
            && result
                .insert(c.id.clone(), c.description.kind.map_or(0, |v| v as u8))
                .is_some()
        {
            return Err(format!("Ambiguous car {}.", c.id).into());
        }
    }
    Ok(result)
}

type Words = (
    ovol::models::records::league::EventWords,
    BTreeSet<String>,
    BTreeSet<String>,
);
// Preserve the game's alternative rows as suggestions only. Different
// layouts (and even entirely different circuits) can share a row.
pub fn alternatives(root: &Path, id: &str) -> Result<BTreeSet<String>> {
    words(root)?;
    Ok(ALTERNATIVES
        .get()
        .and_then(|rows| rows.get(id))
        .cloned()
        .unwrap_or_default())
}
static ALTERNATIVES: OnceLock<std::collections::BTreeMap<String, BTreeSet<String>>> = OnceLock::new();

pub fn words(root: &Path) -> Result<Words> {
    static CACHE: OnceLock<(PathBuf, Words)> = OnceLock::new();
    if let Some((dir, w)) = CACHE.get()
        && dir == root
    {
        return Ok(w.clone());
    }
    use ovol::models::records::league::{EventWords, TagWords};
    let original = super::rims::original(root)?;
    let bytes = read(&original, 70_000_000)?;
    if hex(&bytes) != super::STOCK {
        return Err("Original game image changed.".into());
    }
    // The same bounded stock league segment read by retail Player.Stock.
    let mut words = EventWords::default();
    let mut countries = BTreeSet::new();
    let mut pages = BTreeSet::new();
    let mut alternatives = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    for line in std::str::from_utf8(
        bytes
            .get(47_251_168..47_251_168 + 48_474)
            .ok_or("No retail league table.")?,
    )?
    .lines()
    {
        let values = line.split('\t').collect::<Vec<_>>();
        match values.as_slice() {
            ["tag", tag, rest @ ..] => words.car_tags.push(TagWords {
                tags: vec![tag.to_string()],
                words: rest.join(" "),
            }),
            ["race", _, ids @ ..] => {
                let courses = ids.iter().map(|s| s.split('*').next().unwrap()).collect::<Vec<_>>();
                for &key in &courses {
                    alternatives
                        .entry(key.into())
                        .or_default()
                        .extend(courses.iter().filter(|id| **id != key).map(|s| s.to_string()));
                }
            }
            ["rule", "countries", ids @ ..] => countries.extend(ids.iter().map(|s| s.to_string())),
            ["event", _, _, "open", page, ..] => {
                pages.insert(page.to_ascii_lowercase());
            }
            _ => {}
        }
    }
    let _ = ALTERNATIVES.set(alternatives);
    let value = (words, countries, pages);
    let _ = CACHE.set((root.to_owned(), value.clone()));
    Ok(value)
}
pub fn index(root: &Path, game: &str) -> Result<&'static str> {
    Ok(&by_game(root, game)?.digest)
}
pub fn layout(root: &Path) -> Result<serde_json::Value> {
    career(root)?;
    let file = ContentFile::open(&root.join("content/game/game.ovf"))?;
    let id = &file
        .info
        .entries
        .iter()
        .find(|e| e.key.kind == Kind::Source.tag())
        .ok_or("Missing game menu")?
        .key
        .id;
    let mut layout: serde_json::Value = serde_json::from_slice(&decoded(&file, Kind::Source, id)?.1)?;
    let pages = layout["pages"]
        .as_array_mut()
        .filter(|p| p.len() == 12)
        .ok_or("Unknown menu layout")?;
    let tiles = pages[1]["tiles"]
        .as_array_mut()
        .filter(|p| p.len() == 6)
        .ok_or("Unknown career menu")?;
    for (i, t) in tiles.iter_mut().enumerate() {
        t["rect"] = json!([0, 118 * i, 1400, 110]);
    }
    let mut tile = tiles[0].clone();
    tile["id"] = json!("custom-events");
    tile["name"] = json!("Custom Events");
    tile["rect"] = json!([0, 708, 1400, 110]);
    tile["title"] = json!(["Custom Events"]);
    tile["sub"] = json!(["Sprints"]);
    tile["opens"] = json!("Custom Events");
    tile.as_object_mut().ok_or("Missing menu tile")?.remove("screen");
    tiles.push(tile);
    let mut page = tiles[0].clone();
    page["id"] = json!("custom-sprints");
    page["name"] = json!("Sprints");
    page["title"] = json!(["Sprints"]);
    page["sub"] = json!(["Midnight"]);
    pages.push(json!({"name":"Custom Events","parent":"Leagues","ghost":"CUSTOM","tiles":[page]}));
    for page in pages {
        for t in page
            .get_mut("tiles")
            .and_then(|v| v.as_array_mut())
            .into_iter()
            .flatten()
        {
            t.as_object_mut().ok_or("Invalid menu item")?.remove("pictures");
        }
    }
    Ok(layout)
}
