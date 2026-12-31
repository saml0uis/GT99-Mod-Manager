//! A content volume's catalog: one summary line per car and per course, for menus to list, sort and filter
//! without reading the records. Built by the title's install code from the built records, rebuilt with any change
//! to its volume. The player's `meta` fields are not copied in: menus query them beside the catalog.

use crate::format::codec::Codec;

use super::car::Description;
use super::course::Ground;
use super::model::Names;
use super::spec::Layout;

/// The edition a car's content ID names (`gt2-evo5n~aspec` gives `aspec`): another disc's car installed beside
/// the game's own. None: one of the game's own cars.
pub fn edition_tag(id: &str) -> Option<&str> {
    id.split_once('~').map(|(_, t)| t)
}

/// The setting of an edition's car's install step (`Origin::made_by`) naming the game's own car that looks and sounds
/// the same: only its database rows differ.
pub const SAME_LOOK: &str = "same_look";
/// The setting of an edition's new course that its own disc's Arcade Mode does not offer (a license or test course).
pub const NOT_OFFERED: &str = "not_offered";

/// The settings of an edition's install step (`Origin::made_by`) naming the edition: its tag and the label shown
/// with its cars and courses.
pub const SETTING_TAG: &str = "edition";
pub const SETTING_LABEL: &str = "label";

/// The catalog's content ID in each content volume.
pub const CATALOG_ID: &str = "catalog";

/// The catalog's file in each content volume.
pub const CATALOG_FILE: &str = "catalog/catalog.ovf";

/// Where a disc was sold, from its serial's prefix.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// North America (SCUS, SLUS).
    Us,
    /// Europe (SCES, SLES).
    Europe,
    /// Japan and Asia (SCPS, SLPS, SCPM, SCAJ, PAPX).
    Japan,
}

impl Region {
    /// The region a disc serial names (None: not a serial, or a prefix not listed).
    pub fn of_serial(serial: &str) -> Option<Self> {
        let p = serial.get(..4)?.to_ascii_uppercase();
        match p.as_str() {
            "SCUS" | "SLUS" => Some(Self::Us),
            "SCES" | "SLES" => Some(Self::Europe),
            "SCPS" | "SLPS" | "SCPM" | "SCAJ" | "PAPX" => Some(Self::Japan),
            _ => None,
        }
    }
}

/// Where an item came from, as menus show and group it.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct SourceFacts {
    /// The item this one is an edition of (`<id>~<edition>`).
    pub edition_of: Option<String>,
    /// The region of the first disc it was found on.
    pub region: Option<Region>,
}

/// A car's line.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct CarLine {
    /// The content ID.
    pub id: String,
    /// The description, as the built car has it.
    pub description: Description,
    /// Rated power, watts.
    pub power_w: Option<f64>,
    /// Rated torque, newton meters.
    pub torque_nm: Option<f64>,
    /// Mass, kilograms.
    pub mass_kg: Option<f64>,
    /// Length, meters.
    pub length_m: Option<f64>,
    /// Displacement, cubic centimeters.
    pub displacement_cc: Option<f64>,
    /// The drive layout.
    pub layout: Option<Layout>,
    /// Where it came from.
    pub source: SourceFacts,
}

/// A course's layout.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseLayout {
    /// A closed circuit.
    Circuit,
    /// Point to point.
    PointToPoint,
    /// An oval.
    Oval,
    /// A test course.
    Test,
}

/// A course's line.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct CourseLine {
    /// The content ID.
    pub id: String,
    /// Display names by language.
    pub names: Names,
    /// The route's length, meters.
    pub length_m: Option<f64>,
    /// The layout.
    pub layout: Option<CourseLayout>,
    /// The main ground.
    pub surface: Option<Ground>,
    /// The course this one runs in reverse (content ID).
    pub reverse_of: Option<String>,
    /// Where it came from.
    pub source: SourceFacts,
}

/// A content volume's catalog.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    /// The cars, sorted by content ID.
    pub cars: Vec<CarLine>,
    /// The courses, sorted by content ID.
    pub courses: Vec<CourseLine>,
}
