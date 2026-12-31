//! The leagues and the events planned for them (kinds `League`, `EventPlan` and `EventWords`; tags `OVlg`, `OVep`
//! and `OVew`; version 1 each). They are written in `assets/leagues/` and built into the
//! `game` volume by `content/assets`.
//!
//! * [`League`], one record a league under [`league_id`] (`gtl-league-open`): its name, its physics level, its
//!   pages with their events in order, and where the discs' own events go.
//! * [`EventPlan`], one record an event under the event's content ID (`gtl-event-open-sunday`): the [`Event`]
//!   fields that do not depend on what is installed, and the choices that do (each race's courses and the prize
//!   cars, the first installed of each).
//! * [`EventWords`], one record under [`WORDS_ID`]: the course groups (`snow`, `wet`) and what the cars of a
//!   tag are called.
//!
//! [`Program`] is all of them in one value.
//!
//! An `EventPlan` holds, in this order: `event` (the [`Event`] with its ID, names, kind, `group` (the page), `order`,
//! `rules` (the entry rules for the car as raced), `rewards` (credits and points by place, the title bonus) and
//! `params` ([`PART_TIER`], [`LEVEL`], [`APART`], [`PACE`]); it has no races and no prizes), `league`, `format`,
//! `rounds`, `grid`, `prizes`, `prize_when`, `needs`, `rivals_not`, `stock`, `complete` and `series`. Each field is
//! described at [`EventPlan`].

use crate::format::codec::Codec;

use super::event::{Event, Param};

/// How the content IDs of the planned events begin.
pub const EVENT_PREFIX: &str = "gtl-event-";
/// The ID of the one [`EventWords`] record.
pub(crate) const WORDS_ID: &str = "gtl-event-words";
/// The leagues' words, in the order of the ladder.
pub const LEAGUES: [&str; 5] = ["open", "amateur", "professional", "master", "endurance"];

/// The event parameter with the license level whose AI strength the opponents have.
pub const LEVEL: &str = "level";
/// The event parameters with the opponents' fastest and slowest lap on the reference courses, in ms.
pub const PACE: [&str; 2] = ["pace_from_ms", "pace_to_ms"];
/// The event parameter with the place of the license whose graded parts a win may give (0: the first).
pub const PART_TIER: &str = "part_tier";
/// The event parameter of an event in whose field the player's own car is not drawn.
pub const APART: &str = "apart";

/// The ID of league `league`'s record (`open` gives `gtl-league-open`).
pub(crate) fn league_id(league: &str) -> String {
    format!("gtl-league-{league}")
}

/// A page of a league: its tab's name and its events (content IDs) in order.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct LeaguePage {
    pub name: String,
    pub events: Vec<String>,
}

/// Discs' events put in a league by their ID.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    /// An event's content ID, with at most one `*` for any text.
    pub pattern: String,
    /// Why they are not where their license puts them.
    pub reason: String,
}

/// One league.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct League {
    /// Its word, one of [`LEAGUES`].
    pub id: String,
    /// Its name on the page.
    pub name: String,
    /// The physics level its events run on (`classic`, `amateur`, `professional`, `master`).
    pub physics: String,
    /// Its pages, in the order of the tabs.
    pub pages: Vec<LeaguePage>,
    /// The license levels whose disc events it holds, lowercase (`b`, `ia`; `none`: events that ask for no
    /// license).
    pub licenses: Vec<String>,
    /// The disc events it holds whatever their license. A pattern decides before a license level does.
    pub events: Vec<Placed>,
    /// The kinds of disc event it holds whatever else fits (`endurance`). A kind decides before a pattern does.
    pub kinds: Vec<String>,
}

/// A named list of courses (`snow`, `wet`), by content ID.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct CourseGroup {
    pub name: String,
    pub courses: Vec<String>,
}

/// What the cars of one tag, or of several tags together, are called in an event's rules.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct TagWords {
    /// The tag; several tags for an event that takes all of them.
    pub tags: Vec<String>,
    /// The words (`K cars`).
    pub words: String,
}

/// The words and lists every event shares.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct EventWords {
    pub course_groups: Vec<CourseGroup>,
    pub car_tags: Vec<TagWords>,
}

impl EventWords {
    /// The courses of group `name` (none: no such group).
    pub fn courses(&self, name: &str) -> &[String] {
        self.course_groups.iter().find(|g| g.name == name).map_or(&[], |g| &g.courses)
    }

    /// What the cars with the tags `tags` are called (None: there are no words for exactly these).
    pub fn tag_words(&self, tags: &[&str]) -> Option<&str> {
        let same = |t: &&TagWords| t.tags.iter().map(String::as_str).eq(tags.iter().copied());
        self.car_tags.iter().find(same).map(|t| t.words.as_str())
    }
}

/// How an event's races belong together.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Format {
    /// The races stand alone: any order, each pays on its own.
    #[default]
    Single = 0,
    /// The races in order, points by place; the standings pay the title bonus and the prize.
    Series = 1,
    /// One long race with tire wear and pit stops, saved at the stops.
    Endurance = 2,
}

/// One course a race can be on.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct RoundCourse {
    /// The course's content ID.
    pub id: String,
    /// Its own laps, for a stand-in much shorter or longer than the wanted course (none: the race's).
    pub laps: Option<u32>,
}

/// One race of a plan.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Round {
    /// The laps (0 for a race by the clock).
    pub laps: u32,
    /// The minutes of a race by the clock: it ends as the first car crosses the line after so long.
    pub minutes: Option<u16>,
    /// The wanted course, then its stand-ins: the race is on the first one installed.
    pub courses: Vec<RoundCourse>,
}

/// What has to be installed for an event to be listed.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Need {
    /// One of its prize cars.
    Prize = 0,
    /// A course of the group `wet` among its races.
    Wet = 1,
}

/// A tag no opponent has when a race is on one of the courses (the player's car may have it).
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct RivalsNot {
    pub tag: String,
    pub courses: Vec<String>,
}

/// When an event of single races is done.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Complete {
    /// Every race won.
    #[default]
    AllWon = 0,
    /// Every race finished, in any place.
    AllFinished = 1,
    /// One race won.
    AnyWon = 2,
}

/// What leaving a series between two races does.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Leave {
    /// The standings are kept and the series is taken up again at the next race.
    #[default]
    Resume = 0,
    /// The series is given up.
    Forfeit = 1,
}

/// How a series is raced.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeriesRules {
    /// Every race in the car the first one was entered with.
    pub same_car: bool,
    /// The car's parts and settings may change between two races.
    pub tuning_between: bool,
    pub leave: Leave,
}

impl Default for SeriesRules {
    fn default() -> Self {
        SeriesRules { same_car: true, tuning_between: true, leave: Leave::Resume }
    }
}

/// An event before it is put on what is installed.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct EventPlan {
    /// The record but for its races and prizes.
    pub event: Event,
    /// The league's word, one of [`LEAGUES`].
    pub league: String,
    pub format: Format,
    pub rounds: Vec<Round>,
    /// The cars on the grid, the player's too.
    pub grid: u32,
    /// The prize car, then its stand-ins: the first one installed is the prize.
    pub prizes: Vec<String>,
    /// What wins the prize (`win`, `series_win`); None: a series by its standings, any other event by a win.
    pub prize_when: Option<String>,
    pub needs: Vec<Need>,
    pub rivals_not: Option<RivalsNot>,
    /// The entry rules for the car as bought, named as `event.rules` are.
    pub stock: Vec<Param>,
    pub complete: Complete,
    pub series: SeriesRules,
}

/// Every league, every plan and the shared words.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Program {
    /// In the order of [`LEAGUES`].
    pub leagues: Vec<League>,
    pub words: EventWords,
    /// In the order of the leagues' pages (`event.order` counts them from 0).
    pub plans: Vec<EventPlan>,
}

#[cfg(test)]
mod tests;
