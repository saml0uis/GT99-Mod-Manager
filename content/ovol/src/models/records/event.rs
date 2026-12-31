//! The career records: events, licenses and completion awards. One shape for every title and for the game's own.
//!
//! * [`Event`] (kind Event): a race, a series, an endurance race, a challenge (GT4 missions, special conditions,
//!   coffee breaks), a license test, an Arcade race or a time trial: its races in order, its entry rules, its rewards.
//! * [`License`] (kind License): one level of a title's license ladder: its order, what unlocks it, its tests (Events
//!   of kind `license_test`), its rewards.
//! * [`Award`] (kind Award): a reward for a share of the career done (GT3 50 / 75 / 100 %, GT4 25 / 50 / 100 %).
//!
//! **Raw data, flexible shape.** The records hold each title's values as the title stores them
//! (credits as stored, codes as stored, times in the stored unit); what a value means in play is the career code's
//! business, not the record's. The common skeleton (ID, names, kind, races by course ID, rewards by place) is typed;
//! everything a title has beyond it is a [`Param`]: a named [`Value`], so a title fills its own fields without a new
//! Rust field per title, and the game's own events use the same names.
//!
//! **References:** courses and cars by content ID (`gt2-laguna`, `gt4-...`), so an event of the game's own mixes any
//! installed title's content; a reference the title gives as its own code (a car code, a pool number) is kept as a
//! `Param` until the install resolves it. Where the record came from: the title's rows ([`RowRef`]) and the item's
//! [`Origin`](super::origin::Origin) (none for the game's own).

use crate::format::codec::Codec;

use super::model::{Names, RowRef};
use super::value::Value;

/// The content file of a title's career records (events and licenses), in the title's volume.
pub const FILE: &str = "career.ovf";

/// A named raw value: a title's own field (`power_max`, `start_speed_kmh`, `need_drivetrain`, `fee`). Names are
/// lowercase `a-z 0-9 _`; the value is as the title stores it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Param {
    /// The name.
    pub name: String,
    /// The value, raw.
    pub value: Value,
}

/// What an event is. `Other` keeps a title's own kind label when none of these fits.
#[derive(Codec, Clone, Debug, PartialEq)]
pub enum EventKind {
    /// One race.
    Race,
    /// A series of races scored together (championship, cup).
    Series,
    /// A long race (endurance).
    Endurance,
    /// A rally or dirt event.
    Rally,
    /// A free run or free race.
    FreeRun,
    /// A machine test (top speed, acceleration, Power and Speed).
    MachineTest,
    /// A challenge with a goal other than finishing first: GT4 missions, special conditions, coffee breaks.
    Challenge,
    /// A paid course day (GT4 course events).
    CourseDay,
    /// A license test.
    LicenseTest,
    /// An Arcade race.
    ArcadeRace,
    /// An Arcade time trial.
    ArcadeTimeTrial,
    /// An Arcade battle (2 players).
    ArcadeBattle,
    /// A title's own kind (its label).
    Other(String),
}

/// One race of an event.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Race {
    /// The course's content ID; `None` when the title draws it from a list (see `courses`).
    pub course: Option<String>,
    /// The courses the title picks from (GT2's random list), content IDs; empty when `course` is set.
    pub courses: Vec<String>,
    /// Laps (None: the title gives none, or the race is not lap-based).
    pub laps: Option<u32>,
    /// The opponents' cars, content IDs where the title names them (a pool or code list stays in `params`).
    pub opponents: Vec<String>,
    /// Target values by grade, best first (gold, silver, bronze, and more where the title has them), in the
    /// title's stored unit (`params` names it: `target_unit`).
    pub targets: Vec<i64>,
    /// Everything else the title stores for this race (start type and speed, time limit, section, grid).
    pub params: Vec<Param>,
}

/// A prize car and what wins it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Prize {
    /// The car: a content ID, or the title's own car code until the install resolves it.
    pub car: String,
    /// What wins it, as a label: `win`, `series_win`, `all_gold`, `all_silver`, `pass`, `place_<n>`, `share_<pct>`,
    /// or the title's own.
    pub condition: String,
    /// When several prizes share a condition, how one is chosen: `all`, `random_one`, or the title's own.
    pub pick: String,
}

/// What an event, license or award pays. Amounts are raw (as stored: GT2, GT3 and GT4 store credits / 100).
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Rewards {
    /// Credits by finishing place, 1st first.
    pub credits_by_place: Vec<u32>,
    /// Series points by place, 1st first.
    pub points_by_place: Vec<u32>,
    /// Credits by grade, best first (license tests, challenges).
    pub credits_by_grade: Vec<u32>,
    /// A series or completion bonus.
    pub bonus: Option<u32>,
    /// Prize cars.
    pub prizes: Vec<Prize>,
    /// Anything else (pole prize, fee, scale).
    pub params: Vec<Param>,
}

/// An event.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Event {
    /// The content ID: `<title>-event-<native id>` for a disc event, `gtl-event-<name>` for the game's own.
    pub id: String,
    /// Display names by language (empty: the title links none).
    pub names: Names,
    /// What it is.
    pub kind: EventKind,
    /// The title's grouping as its own label (tier, hall, license level, mission set), if any.
    pub group: Option<String>,
    /// Its position within the group or the title's list.
    pub order: u32,
    /// Its races, in order.
    pub races: Vec<Race>,
    /// The License it needs (content ID), if any.
    pub license: Option<String>,
    /// Events that must be done first (content IDs).
    pub requires: Vec<String>,
    /// Entry rules, raw (`power_max`, `drivetrain`, `year_min`, `cars`, `tires`, ...).
    pub rules: Vec<Param>,
    /// What it pays.
    pub rewards: Rewards,
    /// Anything else the title stores for the event.
    pub params: Vec<Param>,
    /// The title's rows it was read from (none for the game's own).
    pub rows: Vec<RowRef>,
}

/// One level of a license ladder.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct License {
    /// The content ID: `<title>-license-<level>` or `gtl-license-<name>`.
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// The title's own label (`B`, `A`, `IC`, `IB`, `IA`, `IS`, `S`, `R`).
    pub level: String,
    /// Its position in the ladder.
    pub order: u32,
    /// Licenses (or events) that unlock it (content IDs); empty: open from the start.
    pub requires: Vec<String>,
    /// Its tests in order: Events of kind `LicenseTest` (content IDs).
    pub tests: Vec<String>,
    /// What it pays (all gold, all silver, pass).
    pub rewards: Rewards,
    /// Anything else (held rule, test order rule, extra unlocks).
    pub params: Vec<Param>,
    /// The title's rows it was read from.
    pub rows: Vec<RowRef>,
}

/// A reward for a share of the career done.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct Award {
    /// The content ID: `<title>-award-<native id>` or `gtl-award-<name>`.
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// What earns it, raw (`share_pct`, `events`, the counted set).
    pub condition: Vec<Param>,
    /// What it pays.
    pub rewards: Rewards,
    /// The title's rows it was read from.
    pub rows: Vec<RowRef>,
}

#[cfg(test)]
mod tests;
