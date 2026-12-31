//! `assets/insert/`: the facts the installers apply and the makers, read into typed schemas and made into
//! the `game` volume's records ([`ovol::insert::Decided`]). The folder holds these files and no others:
//!
//! * `makers.yaml`: the makers, a list. Each: `id` (the permanent maker id), `name` (US English), `kind` (`maker`,
//!   `tuner`, `brand`), and as needed `parent` (a maker id), `country` (ISO 3166 alpha-2, lowercase), `gt1` (GT1's
//!   code letter), `gt2` (GT2's maker byte), `gt3` (GT3's maker string), `gt4` (GT4's maker id) and `note` (kept in
//!   the `Origin` only). It becomes the `Makers` record, sorted by id.
//! * `gt2.yaml`, `gt3.yaml`, `gt4.yaml`: one title's facts, each section a map by content ID in file order:
//!   `makers` (a car's maker id), `notes` (free text), `data_from` (GT4: the car whose data this car shows),
//!   `layouts` (GT3 and GT4: `circuit`, `point-to-point`, `oval`, `test`), and `maker_spellings` (GT2 and GT4: how
//!   the title's names spell a maker, lowercase words to a maker id). Each title takes only its own sections.
//! * `editions.yaml`: `new_makers` (the makers only editions' cars have: `id`, `name`, `kind`, `parent`, `country`,
//!   `note`) and `makers` (an edition's car, `gt2-<code>~<tag>`, to its maker).
//!
//! Every file starts with `version: 1`. A section left out is empty. Checked here, each error with its file and
//! line: IDs (lowercase letters, digits and `-`; a title's items start with its prefix), every maker named is one
//! of the makers (or of `new_makers`), a parent is another maker, a title code names one maker only, no value is
//! empty, an item's `data_from` is not itself. A fact's line is its mark in the items' `Origin`
//! (`assets/insert/gt4.yaml:23`).

use std::path::Path;

use ovol::insert::{Decided, Field, MARK, TOOL, VERSION as STEP_VERSION, layout_name};
use ovol::models::records::catalog::CourseLayout;
use ovol::models::records::insert::{Fact, Insert, Set, Spelling};
use ovol::models::records::meta::{Maker, MakerKind, Makers};
use ovol::models::records::origin::{Origin, Step, Tool};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};

use crate::layers::Merged;
use crate::yaml::{self, Spanned};

/// The folder, under the assets folder.
pub(crate) const FOLDER: &str = "insert";
/// The makers.
pub(crate) const MAKERS: &str = "makers.yaml";
/// The editions' facts.
pub(crate) const EDITIONS: &str = "editions.yaml";
/// The files the folder holds.
pub(crate) const FILES: [&str; 5] = [MAKERS, EDITIONS, "gt2.yaml", "gt3.yaml", "gt4.yaml"];
/// The schema version these files are written in.
pub(crate) const VERSION: u32 = 1;

/// A map in file order (a repeated key is the reader's error).
#[derive(Debug)]
pub(crate) struct Ordered<V>(pub Vec<(String, Spanned<V>)>);

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Ordered(Vec::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Each<V>(std::marker::PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for Each<V> {
            type Value = Ordered<V>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map by ID")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Ordered<V>, A::Error> {
                let mut all = Vec::new();
                while let Some(e) = m.next_entry::<String, Spanned<V>>()? {
                    all.push(e);
                }
                Ok(Ordered(all))
            }
        }
        d.deserialize_map(Each(std::marker::PhantomData))
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
enum KindYaml {
    Maker,
    Tuner,
    Brand,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
enum LayoutYaml {
    Circuit,
    PointToPoint,
    Oval,
    Test,
}

impl LayoutYaml {
    fn record(self) -> CourseLayout {
        match self {
            LayoutYaml::Circuit => CourseLayout::Circuit,
            LayoutYaml::PointToPoint => CourseLayout::PointToPoint,
            LayoutYaml::Oval => CourseLayout::Oval,
            LayoutYaml::Test => CourseLayout::Test,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MakerYaml {
    id: Spanned<String>,
    name: Spanned<String>,
    kind: Spanned<KindYaml>,
    #[serde(default)]
    parent: Option<Spanned<String>>,
    #[serde(default)]
    country: Option<Spanned<String>>,
    #[serde(default)]
    gt1: Option<Spanned<String>>,
    #[serde(default)]
    gt2: Option<Spanned<u8>>,
    #[serde(default)]
    gt3: Option<Spanned<String>>,
    #[serde(default)]
    gt4: Option<Spanned<u8>>,
    #[serde(default)]
    note: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MakersFile {
    version: Spanned<u32>,
    makers: Vec<MakerYaml>,
}

/// A maker of `new_makers`: no title codes (no disc names it).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NewMakerYaml {
    id: Spanned<String>,
    name: Spanned<String>,
    kind: Spanned<KindYaml>,
    #[serde(default)]
    parent: Option<Spanned<String>>,
    #[serde(default)]
    country: Option<Spanned<String>>,
    #[serde(default)]
    note: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditionsFile {
    version: Spanned<u32>,
    #[serde(default)]
    new_makers: Vec<NewMakerYaml>,
    #[serde(default)]
    makers: Ordered<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gt2File {
    version: Spanned<u32>,
    #[serde(default)]
    makers: Ordered<String>,
    #[serde(default)]
    notes: Ordered<String>,
    #[serde(default)]
    maker_spellings: Ordered<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gt3File {
    version: Spanned<u32>,
    #[serde(default)]
    layouts: Ordered<LayoutYaml>,
    #[serde(default)]
    makers: Ordered<String>,
    #[serde(default)]
    notes: Ordered<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gt4File {
    version: Spanned<u32>,
    #[serde(default)]
    makers: Ordered<String>,
    #[serde(default)]
    notes: Ordered<String>,
    #[serde(default)]
    data_from: Ordered<String>,
    #[serde(default)]
    layouts: Ordered<LayoutYaml>,
    #[serde(default)]
    maker_spellings: Ordered<String>,
}

/// A title file's sections, the same for every title.
#[derive(Default)]
struct Sections {
    makers: Ordered<String>,
    notes: Ordered<String>,
    data_from: Ordered<String>,
    layouts: Ordered<LayoutYaml>,
    spellings: Ordered<String>,
}

/// The errors of one file, each with its line. With `layers`, the file is a merged document and each error names
/// the layer's file and line.
pub(crate) struct Errors<'a> {
    pub(crate) file: &'a str,
    pub(crate) layers: Option<&'a Merged>,
    pub(crate) all: Vec<String>,
}

impl Errors<'_> {
    pub(crate) fn at<T>(&mut self, s: &Spanned<T>, what: impl std::fmt::Display) {
        let l = &s.referenced;
        self.all.push(match self.layers {
            Some(m) => m.error(l.line(), l.column(), what),
            None => format!("{}:{}:{}: {what}", self.file, l.line(), l.column()),
        });
    }

    pub(crate) fn done(self) -> Result<(), String> {
        if self.all.is_empty() { Ok(()) } else { Err(self.all.join("\n")) }
    }
}

fn line<T>(s: &Spanned<T>) -> u32 {
    u32::try_from(s.referenced.line()).unwrap_or(u32::MAX)
}

/// Whether `s` is an ID: lowercase ASCII letters, digits and `-` (and `~` where `tilde`), not empty.
pub(crate) fn is_id(s: &str, tilde: bool) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || tilde && b == b'~')
}

/// The file as the marks name it (`assets/insert/gt4.yaml`).
pub(crate) fn mark_file(name: &str) -> String {
    format!("assets/{FOLDER}/{name}")
}

fn version(e: &mut Errors<'_>, v: &Spanned<u32>) {
    if v.value != VERSION {
        e.at(v, format!("version {}: this build reads version {VERSION}", v.value));
    }
}

/// One maker as the record has it, and its marks: (field, value, line) in the record's field order.
type Marked = (Maker, Vec<(Field, String, u32)>);

/// A maker's fields as written (`new_makers` have no title codes).
struct MakerIn<'a> {
    id: &'a Spanned<String>,
    name: &'a Spanned<String>,
    kind: &'a Spanned<KindYaml>,
    parent: Option<&'a Spanned<String>>,
    country: Option<&'a Spanned<String>>,
    gt1: Option<&'a Spanned<String>>,
    gt2: Option<&'a Spanned<u8>>,
    gt3: Option<&'a Spanned<String>>,
    gt4: Option<&'a Spanned<u8>>,
    note: Option<&'a Spanned<String>>,
}

/// A text value, marked; an error when it is empty.
fn text(
    e: &mut Errors<'_>,
    marks: &mut Vec<(Field, String, u32)>,
    f: Field,
    v: Option<&Spanned<String>>,
) -> Option<String> {
    let v = v?;
    if v.value.trim().is_empty() {
        e.at(v, format!("{} is empty", f.name()));
    }
    marks.push((f, v.value.clone(), line(v)));
    Some(v.value.clone())
}

/// A title's number code, marked.
fn num(marks: &mut Vec<(Field, String, u32)>, f: Field, v: Option<&Spanned<u8>>) -> Option<u8> {
    let v = v?;
    marks.push((f, v.value.to_string(), line(v)));
    Some(v.value)
}

fn maker(e: &mut Errors<'_>, m: MakerIn<'_>) -> Marked {
    if !is_id(&m.id.value, false) {
        e.at(m.id, format!("`{}`: not a maker id (lowercase letters, digits, `-`)", m.id.value));
    }
    let (kind, kind_name) = match m.kind.value {
        KindYaml::Maker => (MakerKind::Maker, "maker"),
        KindYaml::Tuner => (MakerKind::Tuner, "tuner"),
        KindYaml::Brand => (MakerKind::Brand, "brand"),
    };
    let mut marks = Vec::new();
    let name = text(e, &mut marks, Field::Name, Some(m.name)).unwrap_or_default();
    marks.push((Field::Kind, kind_name.into(), line(m.kind)));
    let maker = Maker {
        id: m.id.value.clone(),
        names: vec![("en-US".to_string(), name)],
        kind,
        parent: text(e, &mut marks, Field::Parent, m.parent),
        country: text(e, &mut marks, Field::Country, m.country),
        gt1: text(e, &mut marks, Field::Gt1, m.gt1),
        gt2: num(&mut marks, Field::Gt2, m.gt2),
        gt3: text(e, &mut marks, Field::Gt3, m.gt3),
        gt4: num(&mut marks, Field::Gt4, m.gt4),
    };
    text(e, &mut marks, Field::Note, m.note);
    if let Some(p) = m.parent.filter(|p| !is_id(&p.value, false)) {
        e.at(p, format!("parent `{}`: not a maker id", p.value));
    }
    let lower = |v: &str, n: usize| v.len() == n && v.bytes().all(|b| b.is_ascii_lowercase());
    if let Some(c) = m.country.filter(|c| !lower(&c.value, 2)) {
        e.at(c, format!("country `{}`: not an ISO 3166 alpha-2 code in lowercase", c.value));
    }
    if let Some(c) = m.gt1.filter(|c| !lower(&c.value, 1)) {
        e.at(c, format!("gt1 `{}`: not one lowercase letter", c.value));
    }
    (maker, marks)
}

/// The `Origin` marking `marked` (file order) as one [`TOOL`] step, the way every install writes it into `meta`.
fn marked_origin(file: &str, marked: &[Marked]) -> Origin {
    let mut settings = Vec::new();
    for (_, marks) in marked {
        for (f, v, l) in marks {
            settings.push((f.name().to_string(), v.clone()));
            settings.push((MARK.to_string(), format!("{file}:{l}")));
        }
    }
    let step = Step { tool: Tool { name: TOOL.into(), version: Some(STEP_VERSION) }, settings };
    Origin { made_by: if marked.is_empty() { Vec::new() } else { vec![step] }, ..Origin::default() }
}

/// The makers sorted by id: an error for an id twice, a parent that is no other maker (of `marked` or `also`), a
/// title code twice.
fn makers_record(e: &mut Errors<'_>, marked: &[Marked], spans: &[&Spanned<String>], also: &[Maker]) -> Makers {
    let mut seen: Vec<&str> = Vec::new();
    for ((m, _), s) in marked.iter().zip(spans) {
        if seen.contains(&m.id.as_str()) || also.iter().any(|a| a.id == m.id) {
            e.at(s, format!("maker {} again", m.id));
        }
        seen.push(&m.id);
    }
    for ((m, marks), s) in marked.iter().zip(spans) {
        if let Some(p) = &m.parent
            && (*p == m.id || !seen.contains(&p.as_str()) && !also.iter().any(|a| a.id == *p))
        {
            let l = marks.iter().find(|x| x.0 == Field::Parent).map_or(0, |x| x.2);
            e.all.push(format!("{}:{l}: {} parent {p}: no other maker of that id", e.file, s.value));
        }
    }
    for f in [Field::Gt1, Field::Gt2, Field::Gt3, Field::Gt4] {
        let mut by: Vec<(&str, &str)> = Vec::new();
        for (m, marks) in marked {
            for (_, v, l) in marks.iter().filter(|x| x.0 == f) {
                if let Some((_, other)) = by.iter().find(|(x, _)| x == v) {
                    e.all.push(format!("{}:{l}: {} {} = {v} already names {other}", e.file, m.id, f.name()));
                }
                by.push((v, &m.id));
            }
        }
    }
    let mut makers: Vec<Maker> = marked.iter().map(|(m, _)| m.clone()).collect();
    makers.sort_by(|a, b| a.id.cmp(&b.id));
    Makers { makers }
}

/// Reads `dir` (the `insert` folder) into what the `game` volume holds. Every error of a file is listed, each with
/// its line; the first file with errors stops the read.
pub(crate) fn read(dir: &Path) -> Result<Decided, String> {
    for (name, p) in crate::entries(dir).map_err(|e| e.to_string())? {
        if !FILES.contains(&name.as_str()) || !p.is_file() {
            return Err(format!("{}: not a file the build knows ({FOLDER}/ holds {})", p.display(), FILES.join(", ")));
        }
    }
    let path = |n: &str| dir.join(n);
    let mf: MakersFile = yaml::read(&path(MAKERS)).map_err(|e| e.to_string())?;
    let file = mark_file(MAKERS);
    let mut e = Errors { file: &file, layers: None, all: Vec::new() };
    version(&mut e, &mf.version);
    let marked: Vec<Marked> = mf
        .makers
        .iter()
        .map(|m| {
            let (gt1, gt2, gt3, gt4) = (m.gt1.as_ref(), m.gt2.as_ref(), m.gt3.as_ref(), m.gt4.as_ref());
            let (parent, country, note) = (m.parent.as_ref(), m.country.as_ref(), m.note.as_ref());
            let (id, name, kind) = (&m.id, &m.name, &m.kind);
            maker(&mut e, MakerIn { id, name, kind, parent, country, gt1, gt2, gt3, gt4, note })
        })
        .collect();
    let spans: Vec<&Spanned<String>> = mf.makers.iter().map(|m| &m.id).collect();
    let makers = makers_record(&mut e, &marked, &spans, &[]);
    let makers_origin = marked_origin(&file, &marked);
    e.done()?;

    let ef: EditionsFile = yaml::read(&path(EDITIONS)).map_err(|e| e.to_string())?;
    let file = mark_file(EDITIONS);
    let mut e = Errors { file: &file, layers: None, all: Vec::new() };
    version(&mut e, &ef.version);
    let own: Vec<Marked> = ef
        .new_makers
        .iter()
        .map(|m| {
            let (parent, country, note) = (m.parent.as_ref(), m.country.as_ref(), m.note.as_ref());
            let (id, name, kind) = (&m.id, &m.name, &m.kind);
            let (gt1, gt2, gt3, gt4) = (None, None, None, None);
            maker(&mut e, MakerIn { id, name, kind, parent, country, gt1, gt2, gt3, gt4, note })
        })
        .collect();
    let spans: Vec<&Spanned<String>> = ef.new_makers.iter().map(|m| &m.id).collect();
    let editions_makers = makers_record(&mut e, &own, &spans, &makers.makers);
    let editions_makers_origin = marked_origin(&file, &own);
    let known = |id: &str| makers.makers.iter().chain(&editions_makers.makers).any(|m| m.id == id);
    let mut facts = Vec::new();
    for (car, m) in &ef.makers.0 {
        if !is_id(car, true) || !car.starts_with("gt2-") || !car.contains('~') {
            e.at(m, format!("`{car}`: not an edition's car (gt2-<code>~<tag>)"));
        }
        if !known(&m.value) {
            e.at(m, format!("{car}: no maker {}", m.value));
        }
        facts.push(Fact { id: car.clone(), set: Set::Maker(m.value.clone()), line: line(m) });
    }
    let editions = Insert { file: file.clone(), facts, spellings: Vec::new() };
    e.done()?;

    let mut titles = Vec::new();
    for title in ovol::io::game::TITLES {
        let name = format!("{title}.yaml");
        let (v, s) = match title {
            "gt2" => {
                let f: Gt2File = yaml::read(&path(&name)).map_err(|e| e.to_string())?;
                let spellings = f.maker_spellings;
                let s = Sections { makers: f.makers, notes: f.notes, spellings, ..Sections::default() };
                (f.version, s)
            }
            "gt3" => {
                let f: Gt3File = yaml::read(&path(&name)).map_err(|e| e.to_string())?;
                (f.version, Sections { makers: f.makers, notes: f.notes, layouts: f.layouts, ..Sections::default() })
            }
            _ => {
                let f: Gt4File = yaml::read(&path(&name)).map_err(|e| e.to_string())?;
                let s = Sections {
                    makers: f.makers,
                    notes: f.notes,
                    data_from: f.data_from,
                    layouts: f.layouts,
                    spellings: f.maker_spellings,
                };
                (f.version, s)
            }
        };
        let file = mark_file(&name);
        let mut e = Errors { file: &file, layers: None, all: Vec::new() };
        version(&mut e, &v);
        let r = title_record(&mut e, title, &file, &s, &known);
        e.done()?;
        titles.push((title.to_string(), r));
    }
    Ok(Decided { makers, makers_origin, titles, editions, editions_makers, editions_makers_origin })
}

/// One title's record from its sections: every fact in file order.
fn title_record(e: &mut Errors<'_>, title: &str, file: &str, s: &Sections, known: &dyn Fn(&str) -> bool) -> Insert {
    let prefix = format!("{title}-");
    let mut facts = Vec::new();
    let mut item = |e: &mut Errors<'_>, id: &str, at: &Spanned<String>, what: &str, set: Set| {
        if !is_id(id, false) || !id.starts_with(&prefix) {
            e.at(at, format!("`{id}`: not a {title} content ID ({prefix}..., lowercase letters, digits, `-`)"));
        }
        if at.value.trim().is_empty() {
            e.at(at, format!("{id} {what}: empty"));
        }
        facts.push(Fact { id: id.into(), set, line: line(at) });
    };
    for (id, v) in &s.makers.0 {
        if !known(&v.value) {
            e.at(v, format!("{id}: no maker {} in {MAKERS}", v.value));
        }
        item(e, id, v, "maker", Set::Maker(v.value.clone()));
    }
    for (id, v) in &s.data_from.0 {
        if v.value == *id {
            e.at(v, format!("{id} data_from names itself"));
        } else if !is_id(&v.value, false) || !v.value.starts_with(&prefix) {
            e.at(v, format!("{id} data_from `{}`: not a {title} content ID", v.value));
        }
        item(e, id, v, "data_from", Set::DataFrom(v.value.clone()));
    }
    for (id, v) in &s.notes.0 {
        item(e, id, v, "note", Set::Note(v.value.clone()));
    }
    for (id, v) in &s.layouts.0 {
        let l = v.value.record();
        let at = Spanned { value: layout_name(l).to_string(), referenced: v.referenced, defined: v.defined };
        item(e, id, &at, "layout", Set::Layout(l));
    }
    // (sections in any order: the facts as the file has them)
    facts.sort_by_key(|f| f.line);
    let mut spellings = Vec::new();
    for (words, m) in &s.spellings.0 {
        let lower = words.chars().all(|c| !c.is_uppercase());
        if words.trim().is_empty() || !lower || words.trim() != words {
            e.at(m, format!("`{words}`: maker spellings are lowercase words"));
        }
        if !known(&m.value) {
            e.at(m, format!("{words}: no maker {} in {MAKERS}", m.value));
        }
        spellings.push(Spelling { words: words.clone(), maker: m.value.clone() });
    }
    Insert { file: file.to_string(), facts, spellings }
}

#[cfg(test)]
mod tests;
