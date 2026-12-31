//! The insert facts: facts about a title's cars and courses that its disc does not give, keyed by content ID.
//! They are written in `assets/insert/` and held by the `game` volume ([`Decided`]).
//! A title's installer applies its facts as the last step of each item and marks every applied value in the item's
//! `Origin` ([`Inserts::step`]).

use crate::format::Error;
use crate::models::records::catalog::CourseLayout;
use crate::models::records::insert::{Insert, Set};
use crate::models::records::meta::{Maker, Makers};
use crate::models::records::origin::{Origin, Step, Tool};

/// The tool an applied entry's `Origin` step names.
pub const TOOL: &str = "ovol-install insert";
/// Its version: another version makes the marked items stale.
pub const VERSION: u32 = 1;
/// The setting naming where an applied value came from (`<file>:<line>`).
pub const MARK: &str = "insert";
/// The note of a car file the game does not offer (name, maker and spec left blank unless an entry gives them).
pub const NOT_IN_GAME: &str = "not in game";

/// A field an entry sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    /// The maker: a maker id (`Description::maker`).
    Maker,
    /// The content ID of the item whose data (a car's description, spec and rows) this item shows.
    DataFrom,
    /// A free-text note (e.g. [`NOT_IN_GAME`]).
    Note,
    /// A course's layout (`CourseLine::layout`): `circuit`, `point-to-point`, `oval` or `test`.
    Layout,
    /// A maker's display name, US English (`Maker::names`, `en-US`; makers).
    Name,
    /// A maker's kind: `maker`, `tuner` or `brand` (`Maker::kind`; makers).
    Kind,
    /// The maker id a maker belongs under (`Maker::parent`; makers).
    Parent,
    /// A maker's country, ISO 3166 alpha-2 lowercase (`Maker::country`; makers).
    Country,
    /// GT1's code letter for the maker (`Maker::gt1`; makers).
    Gt1,
    /// GT2's maker byte, 0..=255 (`Maker::gt2`; makers).
    Gt2,
    /// GT3's maker string, the maker's name as GT3 spells it (`Maker::gt3`; makers).
    Gt3,
    /// GT4's maker id, 0..=255 (`Maker::gt4`; makers).
    Gt4,
}

impl Field {
    /// Every field, in the order they are documented.
    pub const ALL: [Field; 12] = [
        Field::Maker,
        Field::DataFrom,
        Field::Note,
        Field::Layout,
        Field::Name,
        Field::Kind,
        Field::Parent,
        Field::Country,
        Field::Gt1,
        Field::Gt2,
        Field::Gt3,
        Field::Gt4,
    ];
    /// The fields of a title's facts (cars and courses).
    pub const ITEM: [Field; 4] = [Field::Maker, Field::DataFrom, Field::Note, Field::Layout];
    /// The fields of a maker.
    pub const MAKER: [Field; 9] = [
        Field::Name,
        Field::Kind,
        Field::Parent,
        Field::Country,
        Field::Gt1,
        Field::Gt2,
        Field::Gt3,
        Field::Gt4,
        Field::Note,
    ];

    /// Its name in the file and in the `Origin` settings.
    pub fn name(self) -> &'static str {
        match self {
            Field::Maker => "maker",
            Field::DataFrom => "data_from",
            Field::Note => "note",
            Field::Layout => "layout",
            Field::Name => "name",
            Field::Kind => "kind",
            Field::Parent => "parent",
            Field::Country => "country",
            Field::Gt1 => "gt1",
            Field::Gt2 => "gt2",
            Field::Gt3 => "gt3",
            Field::Gt4 => "gt4",
        }
    }

    /// The field of a name (None: no such field).
    pub fn parse(s: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.name() == s)
    }
}

/// A layout value as the record's enum (None: not one of `circuit`, `point-to-point`, `oval`, `test`).
pub fn layout(v: &str) -> Option<CourseLayout> {
    Some(match v {
        "circuit" => CourseLayout::Circuit,
        "point-to-point" => CourseLayout::PointToPoint,
        "oval" => CourseLayout::Oval,
        "test" => CourseLayout::Test,
        _ => return None,
    })
}

/// One fact: line `line` (from 1) of its file sets `field` of item `id` to `value`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub line: usize,
    pub id: String,
    pub field: Field,
    pub value: String,
}

/// One file's facts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inserts {
    /// The file as the marks name it (`assets/insert/gt4.yaml`).
    pub file: String,
    /// The entries in file order.
    pub entries: Vec<Entry>,
}

impl Inserts {
    /// The entries of item `id`, in file order.
    pub fn of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries.iter().filter(move |e| e.id == id)
    }

    /// Item `id`'s entry for `field`.
    pub fn get(&self, id: &str, field: Field) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id && e.field == field)
    }

    /// Takes out the entries whose ID `known` refuses (an item the disc at hand does not have) and every `data_from`
    /// whose value it refuses. Returns a line for each.
    pub fn keep_known(&mut self, known: impl Fn(&str) -> bool) -> Vec<String> {
        let file = &self.file;
        let mut gone = Vec::new();
        self.entries.retain(|e| {
            let missing = if !known(&e.id) {
                &e.id
            } else if e.field == Field::DataFrom && !known(&e.value) {
                &e.value
            } else {
                return true;
            };
            gone.push(format!("{file}:{}: not used: no item {missing} on this disc", e.line));
            false
        });
        gone
    }

    /// Errors naming every entry whose field is not one of `fields` (a makers field in a title file, or the other
    /// way round).
    pub fn only(&self, fields: &[Field]) -> Result<(), Error> {
        let bad: Vec<String> = self
            .entries
            .iter()
            .filter(|e| !fields.contains(&e.field))
            .map(|e| {
                format!(
                    "{}:{}: {} is not a field of this file (one of {})",
                    self.file,
                    e.line,
                    e.field.name(),
                    fields.iter().map(|f| f.name()).collect::<Vec<_>>().join(", ")
                )
            })
            .collect();
        if bad.is_empty() {
            Ok(())
        } else {
            Err(Error(bad.join("; ")))
        }
    }

    /// Where entry `e` came from, as its mark names it (`<file>:<line>`).
    pub fn mark(&self, e: &Entry) -> String {
        format!("{}:{}", self.file, e.line)
    }

    /// The `Origin` step marking `applied` (entries of this file): for each, (field, value) then
    /// ([`MARK`], `<file>:<line>`). None when nothing was applied.
    pub fn step(&self, applied: &[&Entry]) -> Option<Step> {
        if applied.is_empty() {
            return None;
        }
        let mut settings = Vec::new();
        for e in applied {
            settings.push((e.field.name().to_string(), e.value.clone()));
            settings.push((MARK.to_string(), self.mark(e)));
        }
        Some(Step {
            tool: Tool {
                name: TOOL.into(),
                version: Some(VERSION),
            },
            settings,
        })
    }
}

/// The editions' facts ([`Decided::editions`]): an edition's car's maker (`gt2-<code>~<tag>`), and the makers the
/// shared list does not have.
#[derive(Clone, Debug, Default)]
pub struct Editions {
    cars: Inserts,
    /// The makers only editions' cars have.
    pub makers: Vec<Maker>,
}

impl Editions {
    /// The maker decided for car `id`.
    pub fn maker_of(&self, id: &str) -> Option<&str> {
        self.cars.get(id, Field::Maker).map(|e| e.value.as_str())
    }

    /// The `Origin` step marking it.
    pub fn step(&self, id: &str) -> Option<Step> {
        self.cars.step(&self.cars.of(id).collect::<Vec<_>>())
    }
}

/// The values an item's `Origin` marks as inserted for `field` (the [`TOOL`] steps' settings), in order.
pub fn inserted(origin: &Origin, field: Field) -> Vec<&str> {
    origin
        .made_by
        .iter()
        .filter(|s| s.tool.name == TOOL)
        .flat_map(|s| s.settings.iter())
        .filter(|(k, _)| k == field.name())
        .map(|(_, v)| v.as_str())
        .collect()
}

/// A layout's name in the files and the marks (`point-to-point`).
pub fn layout_name(l: CourseLayout) -> &'static str {
    match l {
        CourseLayout::Circuit => "circuit",
        CourseLayout::PointToPoint => "point-to-point",
        CourseLayout::Oval => "oval",
        CourseLayout::Test => "test",
    }
}

impl Inserts {
    /// The entries of an insert record, in its order (each fact's line is its line in the record's file).
    pub fn of_record(r: &Insert) -> Inserts {
        let entries = r
            .facts
            .iter()
            .map(|f| {
                let (field, value) = match &f.set {
                    Set::Maker(v) => (Field::Maker, v.clone()),
                    Set::DataFrom(v) => (Field::DataFrom, v.clone()),
                    Set::Note(v) => (Field::Note, v.clone()),
                    Set::Layout(l) => (Field::Layout, layout_name(*l).to_string()),
                };
                Entry { line: f.line as usize, id: f.id.clone(), field, value }
            })
            .collect();
        Inserts { file: r.file.clone(), entries }
    }
}

/// What the installers take from the `game` volume: the makers with the `Origin` every
/// install writes beside them into `meta`, each title's insert facts, and the editions' facts and own makers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decided {
    /// The makers (`makers`).
    pub makers: Makers,
    /// Its `Origin`: one [`TOOL`] step marking every value (field, value, then [`MARK`] and `<file>:<line>`).
    pub makers_origin: Origin,
    /// Each title's facts by title (`gt2`, `gt3`, `gt4`), in that order.
    pub titles: Vec<(String, Insert)>,
    /// The makers of editions' cars (`editions-insert`).
    pub editions: Insert,
    /// The makers only editions' cars have (`editions-makers`), and their `Origin` (marked as `makers_origin`).
    pub editions_makers: Makers,
    pub editions_makers_origin: Origin,
}

impl Decided {
    /// Title `title`'s facts (an error when the volume has none for it).
    pub fn inserts(&self, title: &str) -> Result<Inserts, Error> {
        self.record(title).map(Inserts::of_record)
    }

    /// Title `title`'s record.
    pub fn record(&self, title: &str) -> Result<&Insert, Error> {
        self.titles
            .iter()
            .find(|(t, _)| t == title)
            .map(|(_, r)| r)
            .ok_or_else(|| Error(format!("the game volume has no insert facts for {title}")))
    }

    /// How title `title`'s own names spell a maker: (words, maker id) in file order; none when it has no facts.
    pub fn spellings(&self, title: &str) -> Vec<(String, String)> {
        self.record(title)
            .map(|r| r.spellings.iter().map(|s| (s.words.clone(), s.maker.clone())).collect())
            .unwrap_or_default()
    }

    /// The editions' facts.
    pub fn editions(&self) -> Editions {
        Editions {
            cars: Inserts::of_record(&self.editions),
            makers: self.editions_makers.makers.clone(),
        }
    }

    /// The maker id GT2's maker byte `byte` names (the makers' `gt2` codes).
    pub fn gt2_maker(&self, byte: u8) -> Option<&str> {
        self.makers.makers.iter().find(|m| m.gt2 == Some(byte)).map(|m| m.id.as_str())
    }

    /// The maker id GT4's maker id `id` names (the makers' `gt4` codes).
    pub fn gt4_maker(&self, id: u8) -> Option<&str> {
        self.makers.makers.iter().find(|m| m.gt4 == Some(id)).map(|m| m.id.as_str())
    }

    /// The maker id of GT1's code letter `letter` (the makers' `gt1` codes).
    pub fn gt1_maker(&self, letter: &str) -> Option<&str> {
        self.makers.makers.iter().find(|m| m.gt1.as_deref() == Some(letter)).map(|m| m.id.as_str())
    }
}

#[cfg(test)]
mod tests;
