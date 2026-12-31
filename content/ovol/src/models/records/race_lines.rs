//! An imported course's racing lines and pit lane as the race drives them, made by the installer.
//! Under the course's own ID, beside its [`Physics`](super::course::Physics), whose `ai_lines` stay the
//! disc's. The rules that make them are `systems/course`'s (`course::race_lines`); nothing else does.

use crate::format::codec::Codec;

use super::course::{AiLine, AiNode, Physics};
use super::origin::{Step, Tool};

/// What makes them of a course, as the installer hands it to a title's import.
pub type Liner<'a> = &'a dyn Fn(&Physics) -> Result<RaceLines, String>;

/// The finished racing lines of a course.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct RaceLines {
    /// The version of the rules that made them (`course::race_lines::RULES`).
    pub rules: u32,
    /// The scale the race presents the course at; with `origin_m` and `length` what the lines were made for. The race
    /// refuses lines made for another presentation.
    pub scale: f64,
    /// The point of the course (meters at `scale`) the race has its origin on.
    pub origin_m: [f64; 3],
    /// The lap as raced, in GT2's course units (65,536 to the meter).
    pub length: i32,
    /// Opponents may race here: the main line keeps to the road and off the walls.
    pub opponents: bool,
    /// The lines, by kind in rising order; a line that cannot be raced on is left out, and the pit's (3 and 4) are here
    /// with `pits` only.
    pub lines: Vec<RaceLine>,
    /// What GT2's pit rules need besides lines 3 and 4. None: they cannot run on this course.
    pub pits: Option<PitLane>,
    /// Why there is no pit lane (empty with one).
    pub no_pits: String,
}

impl RaceLines {
    /// The lines in the course record's own frame and form, as its `ai_lines` are: for whatever draws or measures them.
    pub fn in_record(&self) -> Vec<AiLine> {
        let m = |v: i32, axis: usize| ((f64::from(v) / 4096.0 + self.origin_m[axis]) / self.scale) as f32;
        let node = |n: &RaceNode| AiNode {
            arc: n.arc,
            position_m: [m(n.x, 0), m(-n.z, 2)],
            radius_m: (f64::from(n.radius).abs() / 4096.0 / self.scale) as f32,
            raw: vec![i32::from(n.arc), n.x, n.z, n.radius, n.heading],
        };
        self.lines.iter().map(|l| AiLine { kind: l.kind, nodes: l.nodes.iter().map(node).collect() }).collect()
    }

    /// The step that made them, for the course's origin.
    pub fn step(&self) -> Step {
        Step {
            tool: Tool { name: "ovol-install race-lines".into(), version: Some(self.rules) },
            settings: Vec::new(),
        }
    }
}

/// Where the nodes of the pit's two lines lie along the lap: GT2's loader finds another road's place for some.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct PitLane {
    /// Of line 3, the way in and out, a node each.
    pub line: Vec<PitNode>,
    /// Of line 4, the marks: the entry, the boxes, the exit.
    pub marks: Vec<PitNode>,
    /// How much slower than GT2 would a car takes the arc from each node of line 3, km/h.
    pub slower: Vec<u8>,
}

/// The place of a node of the pit's lines.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PitNode {
    /// The route section it lies in, counted as the race has them.
    pub section: u16,
    /// Its distance along the lap, 65,536 to the meter.
    pub distance: i32,
}

/// One finished line.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct RaceLine {
    /// GT2's line kind, as [`AiLine::kind`](super::course::AiLine::kind).
    pub kind: u8,
    /// Its nodes, the first past the lap line first.
    pub nodes: Vec<RaceNode>,
}

/// A node of a finished line: GT2's own five words, in the race's frame, read as they are.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaceNode {
    /// An arc leads to the next node; otherwise a straight.
    pub arc: bool,
    /// x and -z in 4,096ths of a meter.
    pub x: i32,
    pub z: i32,
    /// The arc's radius, 4,096 to the meter, its sign the side (0: a straight).
    pub radius: i32,
    /// The heading, 4,096 to the turn, not wrapped.
    pub heading: i32,
}
