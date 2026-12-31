//! GT2's classic race data (kind Gt2Classic): what GT2's classic physics, its classic
//! camera and its AI read, typed at install from the disc's executable, race overlay, car database, `.tro` files,
//! `.crsinfo` and license demos. GT2 only, written only by GT2's installer; nothing at play time reads a GT2 file.
//!
//! * **Units** are GT2's integers (the classic edge): angles in 4096ths of a turn, Q12 fixed point,
//!   course units (65,536 to the meter), and the stored units the field docs name. No RAM addresses: where a value
//!   comes from in the program files is the installer's business (`content/titles/gt2/src/classic.rs`).
//! * **Keys:** the program tables are one record, [`TABLES_ID`] (`gt2-classic`); the car database's rows
//!   [`CARS_ID`] (`gt2-classic-cars`); the license demos [`DEMOS_ID`] (`gt2-classic-demos`); the rally ghosts
//!   [`RALLY_ID`] (`gt2-rally-ghosts`); all in [`FILE`].
//!   Each GT2 course's classic block is a record under the course's content ID in the course's file (sub 0). A
//!   record holds exactly one of the four parts.
//! * **Version 2** added the car rows and the demos (two more parts, `#[codec(added)]`: a version 1 record reads as
//!   one with neither).
//! * **Version 3** added the event records ([`EVENT_RULES_ID`]: every GT Mode, license and Arcade event record with
//!   its 64 rule bytes typed) and the car models' box facts (`models`, beside the car rows in [`CARS_ID`]), both
//!   `#[codec(added)]`.
//! * **Version 4** (the field) added what GT2's opponent pick and its opponents' set-ups read, all
//!   `#[codec(added)]`: the opponent car records of GT Mode's race database and of Arcade Mode's database
//!   (`opponents`, beside the events in [`EVENT_RULES_ID`]), the pick tables (`picks`: the color letters, Arcade's
//!   events by level and class, its car class lists and the time trial's event, beside the events), the Arcade
//!   database's part rows (`arcade_parts`, beside the car rows in [`CARS_ID`]) and each car's colors and region flags
//!   (`car_colors`, beside the car rows).
//! * **Version 5** added Arcade Mode's course lists (`arcade_courses`, beside the events in [`EVENT_RULES_ID`]),
//!   `#[codec(added)]`.

use crate::format::codec::Codec;
use crate::models::records::gt2_rows::{CarRows, RaceSpec};

/// The content ID of GT2's program tables record.
pub const TABLES_ID: &str = "gt2-classic";
/// The content ID of GT2's car database rows record.
pub const CARS_ID: &str = "gt2-classic-cars";
/// The content ID of GT2's license demos record.
pub const DEMOS_ID: &str = "gt2-classic-demos";
/// The content ID of GT2's rally ghosts record (its `demos` part; GT2 item version 16).
pub const RALLY_ID: &str = "gt2-rally-ghosts";
/// The content ID of GT2's event records (GT Mode, license and Arcade events with their rules; version 3).
pub const EVENT_RULES_ID: &str = "gt2-classic-event-rules";
/// Its content file, in GT2's volume.
pub const FILE: &str = "classic.ovf";

/// GT2's classic race data: the program tables, the car database's rows, the license demos or one course's classic
/// block.
#[derive(Codec, Clone, Debug, PartialEq)]
#[codec(check = crate::format::checks::gt2_classic)]
pub struct Gt2Classic {
    /// The content ID it is keyed by: `gt2-classic`, `gt2-classic-cars`, `gt2-classic-demos` or
    /// `gt2-rally-ghosts`, or a course's ID for its block.
    pub id: String,
    /// The program tables (in `gt2-classic` only).
    pub tables: Option<RaceTables>,
    /// A course's classic block (in a course's record only).
    pub course: Option<ClassicCourse>,
    /// The GT mode car database's rows, every table typed (in `gt2-classic-cars` only; version 2).
    #[codec(added)]
    pub cars: Option<CarRows>,
    /// The license demos in test order (`gt2-classic-demos`; version 2), or the rally events' ghosts
    /// (`gt2-rally-ghosts`; GT2 item version 16).
    #[codec(added)]
    pub demos: Option<Vec<LicenceDemo>>,
    /// The event records of GT Mode, the license tests and Arcade, in database then file order (in
    /// `gt2-classic-event-rules` only; version 3).
    #[codec(added)]
    pub events: Option<Vec<ClassicEvent>>,
    /// The car models' box facts race start reads, in car code order (in `gt2-classic-cars` only, beside `cars`;
    /// version 3).
    #[codec(added)]
    pub models: Option<Vec<CarModelBox>>,
    /// The opponent car records of GT Mode's race database and Arcade Mode's database (in
    /// `gt2-classic-event-rules` only, beside `events`; version 4).
    #[codec(added)]
    pub opponents: Option<Vec<OpponentList>>,
    /// The tables GT2's opponent pick and Arcade's race builders read (in `gt2-classic-event-rules` only, beside
    /// `events`; version 4).
    #[codec(added)]
    pub picks: Option<PickTables>,
    /// The Arcade database's part rows (`carparam/usa_arcade_data.dat` blocks 0 to 29, typed as the GT mode rows; its
    /// `cars` table is empty: block 30 holds events there). Arcade's opponents are built on these (in
    /// `gt2-classic-cars` only, beside `cars`; version 4).
    #[codec(added)]
    pub arcade_parts: Option<CarRows>,
    /// Every car's colors and region flags (`.carinfoa`), in car code order (in `gt2-classic-cars` only, beside
    /// `cars`; version 4).
    #[codec(added)]
    pub car_colors: Option<Vec<CarColors>>,
    /// Arcade Mode's courses in GT2's order, its road list then its dirt list (in `gt2-classic-event-rules` only,
    /// beside `events`; version 5).
    #[codec(added)]
    pub arcade_courses: Option<Vec<ArcadeCourse>>,
}

/// A course of Arcade Mode's lists (version 5).
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct ArcadeCourse {
    /// The course's content ID (`gt2-laguna`).
    pub id: String,
    /// In the dirt list (else the road list).
    pub dirt: bool,
    /// The length GT2 shows, meters.
    pub length_m: u16,
    /// The longest straight GT2 shows, meters.
    pub straight_m: u16,
}

/// The opponent car records of one database (version 4).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct OpponentList {
    /// The database: GT Mode's race database (`carparam/usa_gtmode_race.dat` block 1) or Arcade's
    /// (`carparam/usa_arcade_data.dat` block 31). An event's car word names a record 1-based.
    pub source: EventSource,
    /// The records in stored order.
    pub cars: Vec<OpponentCar>,
}

/// One opponent car record (96 bytes): the car, its parts and its settings over the parts' stock settings.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpponentCar {
    /// The car (GT2's packed car code).
    pub car: u32,
    /// The 27 part indices in stored order (bytes 4 to 57: brake, brake controller, steer, chassis, lightweight,
    /// racing modification, engine, port polish, engine balance, displacement, computer, NA tune, turbo kit,
    /// drivetrain, flywheel, clutch, propeller shaft, gear, suspension, intercooler, muffler, LSD, front tires, rear
    /// tires, ASC, TCS, wheel), each an index into its part table of the record's database.
    pub parts: [u16; 27],
    /// The final drive setting.
    pub final_drive: u16,
    /// The automatic gearbox's level.
    pub auto_level: u8,
    /// LSD initial, accel and decel, front then rear.
    pub lsd: [u8; 6],
    /// Downforce, camber, toe, ride height, springs and stabilizers: front and rear.
    pub downforce: [u8; 2],
    pub camber: [u8; 2],
    pub toe: [u8; 2],
    pub ride_height: [u8; 2],
    pub springs: [u8; 2],
    /// Dampers: bound front low and high, rebound front, bound rear, rebound rear.
    pub dampers: [u8; 8],
    pub stabilizers: [u8; 2],
    pub asc: u8,
    pub tcs: u8,
    /// Bytes 0x59 to 0x5B, not read by the set-up copy.
    pub unread_a: [u8; 3],
    /// The power multiplier x 10 (0: 1000).
    pub power_multiplier: u16,
    /// Bytes 0x5E and 0x5F, not read.
    pub unread_b: u16,
}

/// The tables GT2's opponent pick and Arcade's race builders read (version 4).
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct PickTables {
    /// The letters a color spec names (64; an event car word's color spec indexes it).
    pub color_letters: Vec<u8>,
    /// Arcade's road race events by level (rows: Easy, Normal, Difficult and the hidden fourth) and car class
    /// (columns: S, A, B, C).
    pub arcade_events: Vec<Vec<String>>,
    /// The course flag bit a win at each level sets.
    pub arcade_level_flags: Vec<u8>,
    /// Arcade's car lists by class: 0 S, 1 A, 2 B, 3 C, 4 and 5 (the garages: empty), 6 the race and rally cars;
    /// each car's code as GT2 names it (`skylr`).
    pub arcade_classes: Vec<Vec<String>>,
    /// The time trial's (and battle's) event ID.
    pub time_trial_event: String,
}

/// A car's colors and region flags (`.carinfoa`, version 4).
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct CarColors {
    /// The car (GT2's packed car code).
    pub car: u32,
    /// The region hide flags (1 Japan, 2 US, 4 other PAL languages, 8 PAL English; set: not sold there).
    pub hidden: u8,
    /// The colors in list order: the paint code letters, then each color's 15-bit swatch.
    pub letters: Vec<u8>,
    pub swatches: Vec<u16>,
}

/// The database an event record is in.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventSource {
    /// GT Mode's races (`carparam/usa_gtmode_race.dat`, its event table).
    GtMode,
    /// The license tests (`carparam/usa_license_data.dat`, its test table).
    Licence,
    /// Arcade Mode's events (`carparam/usa_arcade_data.dat`, its event table).
    Arcade,
}

/// A license test's place in GT2's license ladder.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LicenceTestRef {
    /// The license, in GT2's record order: S 0, IA 1, IB 2, IC 3, A 4, B 5.
    pub licence: u8,
    /// The test number, 0-based (`LJB00` is B-1).
    pub test: u8,
}

/// A car an event lists: an entry of the database's car table and the color spec.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventCarWord {
    /// The car table entry, 1-based (the stored word's low 26 bits; the pick reads the low 16).
    pub entry: u32,
    /// The color spec (the word's top 6 bits).
    pub color_spec: u8,
}

/// One event record, every stored value typed: the cars it lists, its rules, its prizes and entry limits.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct ClassicEvent {
    /// The database it is in.
    pub source: EventSource,
    /// The event ID (`GJL0002`, `LJB00`, `A1A`).
    pub event_id: String,
    /// A license test's license and number (license tests only).
    pub licence: Option<LicenceTestRef>,
    /// The course's file stem (`none`: drawn from GT2's random course list).
    pub course: String,
    /// The trackside board set.
    pub board_set: String,
    /// The listed cars, in order (up to 16).
    pub cars: Vec<EventCarWord>,
    /// The rules.
    pub rules: EventRules,
    /// The prize cars (GT2's packed car codes; 0: none), in order.
    pub prize_cars: [u32; 4],
    /// The power limit, PS (0: none).
    pub power_limit_ps: u16,
    /// The championship bonus in hundreds of credits.
    pub championship_bonus_hundreds: u16,
    /// The car-kind rule: 0 any, 1 naturally aspirated only, 2 turbocharged only.
    pub car_kind: u8,
    /// The modification rule: 0 any, 1 no racing modification, 2 racing modification required, 3 no tuning part.
    pub modification: u8,
}

/// An event's 64 rule bytes, every byte in a named field, in stored units.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventRules {
    /// The start speed, km/h; 0: a standing start.
    pub start_speed_kmh: u8,
    /// The laps (255: no lap count, the license point-to-point tests).
    pub laps: u8,
    /// The license test kind: 2 stop in the box, 3 the finish line, 5 laps; 0 in events.
    pub test_kind: u8,
    /// The license an entry needs: 0 none, 1 B, 2 A, 3 IC, 4 IB, 5 IA, 6 S.
    pub licence_required: u8,
    /// Per drive class 0 to 3: the AI cars' front and rear grip, %.
    pub ai_grip: [[u8; 2]; 4],
    /// Per drive class: the AI's throttle cap, %.
    pub ai_throttle_cap: [u8; 4],
    /// Per drive class: the AI's brake margin, %.
    pub ai_brake_margin: [u8; 4],
    /// The rubber band's nine bytes.
    pub rubber_band: [u8; 9],
    /// The tire wear's seven bytes.
    pub tire_wear: [u8; 7],
    /// The license stop box: from the first times 10 m, the second m long.
    pub stop_box: [u8; 2],
    /// Two bytes, 0 in every record.
    pub spare: [u8; 2],
    /// The license targets gold, silver, bronze and kids: (minutes x 100 + seconds, hundredths).
    pub licence_targets: [[u8; 2]; 4],
    /// The license near-miss limit.
    pub near_miss_limit: u8,
    /// A rally (dirt tires required): 1.
    pub rally: u8,
    /// The eligible-car list, 1-based (0: none).
    pub eligible_list: u8,
    /// The drivetrain an entry needs: 0 none, 1 FF, 2 FR, 3 MR, 4 RR, 5 4WD.
    pub drivetrain: u8,
    /// Prize money by place, 1st first, hundreds of credits.
    pub prizes_hundreds: [u16; 6],
}

/// The car model values GT2's race start reads (a car's day model, level of detail 0): the box and the wheel
/// centers, in the model's stored units.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarModelBox {
    /// The car (GT2's packed car code).
    pub car: u32,
    /// The box's x range (low, high), in the level's units.
    pub x: [i16; 2],
    /// The box's z range (low, high), in the level's units.
    pub z: [i16; 2],
    /// The level's scale (its units are 2^(scale - 16) of 1/4096 m).
    pub scale: u16,
    /// The front-left and rear-left wheel centers' x, 1/4096 m.
    pub wheel_x: [i16; 2],
    /// The four wheel centers' z (front left, front right, rear left, rear right), 1/4096 m.
    pub wheel_z: [i16; 4],
}

/// One license demo (`license/a_l*NN.lgf`): the developer's run of a test as GT2 stores it, a RAM image of the race
/// set-up and the player's car block, typed as GT2's demo playback reads it.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct LicenceDemo {
    /// Its file in GT2's volume (`license/a_lib03.lgf`).
    pub file: String,
    /// Set-up bytes 0 to 7: the race options the run was made with (language, damage, laps, tire damage, ...).
    pub options: [u8; 8],
    /// The race kind (3 = license).
    pub race_kind: u8,
    /// The license, in GT2's record order: S 0, IA 1, IB 2, IC 3, A 4, B 5.
    pub licence: u8,
    /// The test number, 0-based.
    pub test: u8,
    /// A standing start (the set-up's start byte is not 0).
    pub standing_start: bool,
    /// The event ID (`LIB03`).
    pub event_id: String,
    /// The course key.
    pub course_key: u32,
    /// The car of entry 0 (GT2's packed car code).
    pub car: u32,
    /// Entry 0's transmission (0 automatic, 1 manual).
    pub transmission: u8,
    /// The stored run's result byte.
    pub stored_result: u8,
    /// The stored run's time, milliseconds (the time the demo shows in brackets).
    pub stored_ms: u32,
    /// The input stream's tick count (the last tick is never played).
    pub ticks: u32,
    /// The pad input per played tick, decoded from the stream's run-length entries (`ticks - 1` of them).
    pub inputs: Vec<PadInput>,
    /// The player's race spec the demo drives with (car block 1, as stored).
    pub spec: RaceSpec,
}

/// One tick of a demo's pad input, as GT2's playback yields it.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadInput {
    /// The command flags byte.
    pub flags: u8,
    /// The buttons byte.
    pub buttons: u8,
    /// Steering, 128 = center.
    pub steer: u8,
    /// Throttle, 0 to 15 (the pedal byte's low four bits).
    pub throttle_step: u8,
    /// Brake, 0 to 15 (the pedal byte's high four bits).
    pub brake_step: u8,
}

/// The tables GT2's race reads from its executable and race overlay.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct RaceTables {
    /// The sine table: 5,120 x Q12, an angle's sine at its index (the cosine is the same table 1,024 entries on).
    #[codec(with = crate::format::codec::block)]
    pub sine: Vec<i16>,
    /// The arctangent table: 4,097 entries, `atan(i / 4096)` in 4096ths of a turn.
    #[codec(with = crate::format::codec::block)]
    pub atan: Vec<i16>,
    /// The arctangent's per-octant sign (mirror) bytes.
    pub atan_mirror: [i8; 8],
    /// The arctangent's per-octant base angles.
    pub atan_base: [i16; 8],
    /// The arcsine table: 4,097 entries, `asin(i / 4096)` in 4096ths of a turn (the camera).
    #[codec(with = crate::format::codec::block)]
    pub asin: Vec<i16>,
    /// `cos(asin(i / 4096))` for 4,096 entries, Q12 (the camera's pole test).
    #[codec(with = crate::format::codec::block)]
    pub asin_cos: Vec<i16>,
    /// The gearbox fill table: 6 bytes per gear count 0 to 7 (the spec expansion reads rows 5 to 7).
    pub gear_fill: [[u8; 6]; 8],
    /// The spring range of the spec expansion: low and high, in 0.1 kgf/mm.
    pub spring_range: [u8; 2],
    /// The LSD kind letters, one ASCII byte per kind (`frnmhvyt` on the US disc).
    pub lsd_letters: [i8; 8],
    /// The AI's line fallback order: 7 rows of 5 line kinds, a negative entry ends a row.
    pub line_fallback: [[i8; 5]; 7],
    /// The analog pedal steps, 16 x Q12.
    pub pedal_steps: [i16; 16],
    /// The analog steering curve (held with the curve button), in order.
    pub analog_curve: Vec<CurvePoint>,
    /// The chase camera's lag gains: one row of two gains per camera setting.
    pub camera_lag: [[i32; 2]; 2],
    /// The smoke puffs' fade cycle, 16 x Q12.
    pub smoke_fade: [i16; 16],
    /// The course whose GT Mode races play start jingle 10 (its file stem).
    pub one_make_course: String,
    /// The XA music tracks (`MUSIC.DAT`), in track order.
    pub xa_tracks: Vec<XaTrack>,
    /// The chase views' offsets, near then far (one player).
    pub chase: [ChaseOffset; 2],
    /// The chase views' offsets, near then far (split screen).
    pub split_chase: [ChaseOffset; 2],
    /// The projection distance H by the field-of-view option (277, 216, 190 on the US disc).
    pub fov_h: [u16; 3],
    /// The 13 on-board views.
    pub onboard: [OnboardView; 13],
    /// The race-start seed data the race expands into surface tables, physics constants and the AI table.
    pub seed: SeedBlock,
}

/// One point of the analog steering curve.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CurvePoint {
    /// The input.
    pub x: i16,
    /// The output.
    pub y: i16,
}

/// One XA music track, in CD sectors.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XaTrack {
    /// Its first sector.
    pub start_sector: u32,
    /// Its end sector.
    pub end_sector: u32,
}

/// A chase camera's offset in its own axes, course units.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChaseOffset {
    /// Up (y).
    pub up: i32,
    /// Back (z).
    pub back: i32,
}

/// One on-board view: the eye offset in the car's axes after turning by `turn`, then the final turn `tilt`.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnboardView {
    /// The eye offset (x, y, z), course units.
    pub offset: [i32; 3],
    /// The first turn: yaw, pitch, roll.
    pub turn: [i16; 3],
    /// The final turn: yaw, pitch, roll.
    pub tilt: [i16; 3],
}

/// The race-start seed data (200 bytes in the race overlay), every byte in a named field, in stored units.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct SeedBlock {
    /// The air factor, tenths (8 = 0.8).
    pub air_factor_tenths: u8,
    /// The slipstream's drag floor, in the same tenths (the floor is this over the air factor).
    pub slipstream_floor_tenths: u8,
    /// The wall scrape's speed loss bytes on tarmac courses.
    pub wall_speed_loss_tarmac: [u8; 2],
    /// The wall scrape's speed loss bytes on dirt courses.
    pub wall_speed_loss_dirt: [u8; 2],
    /// Five bytes no function found reads (kept so the block is whole).
    pub unread_a: [u8; 5],
    /// Points of the rolling-resistance speed curve.
    pub rolling_curve_points: u8,
    /// The curve's speeds, 2 km/h steps.
    pub rolling_curve_speed: [u8; 8],
    /// The curve's factors, permille.
    pub rolling_curve_factor: [u8; 8],
    /// Bump amplitude per surface, mm.
    pub bump_amplitude: [u8; 8],
    /// Rolling resistance per surface, tenths.
    pub rolling_resistance: [u8; 8],
    /// Bump frequency per surface, tenths.
    pub bump_frequency: [u8; 8],
    /// Off-road flag per surface.
    pub off_road: [u8; 8],
    /// The AI table's five rows: drive classes 0 to 3, then dirt.
    pub ai_rows: [AiSeedRow; 5],
    /// The tire squeal and smoke emitter's parameters.
    pub effects: EffectParams,
    /// The player's pedal ramp times.
    pub pedal_ramps: PedalRamps,
    /// Eleven bytes no function found reads (kept so the block is whole).
    pub unread_b: [u8; 11],
    /// The digital steering.
    pub steering: DigitalSteering,
}

/// One AI table row of the seed data (16 bytes), units as stored.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AiSeedRow {
    /// Brake margin divisor (100 = no margin).
    pub brake_margin: u8,
    /// Corner-speed gain, %.
    pub corner_gain_pct: u8,
    /// Corner-speed offset, km/h + 100.
    pub corner_offset_kmh: u8,
    /// Steering gain, %.
    pub steering_gain_pct: u8,
    /// Throttle cut per unit of steering over the limit, %.
    pub over_limit_throttle_cut_pct: u8,
    /// Brake added per unit of steering over the limit, %.
    pub over_limit_brake_add_pct: u8,
    /// The speed where the lookahead reaches its maximum, km/h.
    pub lookahead_full_speed_kmh: u8,
    /// Lookahead minimum, m.
    pub lookahead_min_m: u8,
    /// Lookahead maximum, m.
    pub lookahead_max_m: u8,
    /// The AI's ASC gain, %.
    pub asc_gain_pct: u8,
    /// The AI's ASC threshold, %.
    pub asc_threshold_pct: u8,
    /// The AI's TCS relief slope, tenths.
    pub tcs_slope_tenths: u8,
    /// The AI's TCS knee, %.
    pub tcs_knee_pct: u8,
    /// The AI's TCS gain, tenths.
    pub tcs_gain_tenths: u8,
    /// Grip mix weight (front share), %.
    pub grip_mix_pct: u8,
    /// Not read.
    pub unread: u8,
}

/// The tire squeal and smoke emitter's parameters (40 bytes). Squeal: a wheel not on a kerb. Smoke pairs: tarmac,
/// then off-road (surfaces 2 to 5).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectParams {
    /// Squeal: gain on the contact patch's side speed.
    pub squeal_side_gain: u8,
    /// Squeal: cap of the side-speed term.
    pub squeal_side_cap: u8,
    /// Squeal: gain per unit of wheel spin, %.
    pub squeal_spin_gain: u8,
    /// Squeal: gain per unit of wheel lock, % (stored; GT2's code never reaches it).
    pub squeal_lock_gain: u8,
    /// Squeal: cap of the slip term (and its value at full slip).
    pub squeal_slip_cap: u8,
    /// Squeal: base of the slip term.
    pub squeal_slip_base: u8,
    /// Squeal: volume cap.
    pub squeal_cap: u8,
    /// Squeal: volume floor (below it, silent).
    pub squeal_floor: u8,
    /// Squeal: gain on the bump speed off road, %.
    pub squeal_bump_gain: u8,
    /// Three bytes not read.
    pub unread_a: [u8; 3],
    /// Smoke: gain on the slip direction angle.
    pub smoke_angle_gain: [u8; 2],
    /// Smoke: cap of the angle term.
    pub smoke_angle_cap: [u8; 2],
    /// Smoke: gain per unit of wheel spin, %.
    pub smoke_spin_gain: [u8; 2],
    /// Smoke: gain per unit of wheel lock, %.
    pub smoke_lock_gain: [u8; 2],
    /// Smoke: cap of the slip term (and its value at full slip).
    pub smoke_slip_cap: [u8; 2],
    /// Smoke: base of the slip term.
    pub smoke_slip_base: [u8; 2],
    /// Smoke: intensity cap.
    pub smoke_cap: [u8; 2],
    /// Smoke: intensity floor (below it, none).
    pub smoke_floor: [u8; 2],
    /// Smoke: the pulse counter's limit (a puff when it is reached).
    pub smoke_pulse: [u8; 2],
    /// Smoke off road: gain on the bump speed, %.
    pub smoke_bump_gain: u8,
    /// Smoke off road: cap of the bump term.
    pub smoke_bump_cap: u8,
    /// Eight bytes not read.
    pub unread_b: [u8; 8],
}

/// The player's pedal ramp times, 1/100 s.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PedalRamps {
    /// Throttle on.
    pub throttle_up: u8,
    /// Throttle off.
    pub throttle_down: u8,
    /// Brake on.
    pub brake_up: u8,
    /// Brake off.
    pub brake_down: u8,
    /// Handbrake on.
    pub handbrake_up: u8,
    /// Handbrake off.
    pub handbrake_down: u8,
}

/// The digital steering's constants.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DigitalSteering {
    /// Spring, 1/s^2.
    pub spring: u8,
    /// Damping, tenths of 1/s.
    pub damping_tenths: u8,
    /// Centering, 1/s^2.
    pub centering: u8,
}

/// A GT2 course as its classic physics, its exact road lookup and its AI read it: the section chain, each section's
/// road mesh, collision grid and walls, the splits, the grid and the stored AI lines. Course units (65,536 to the
/// meter) in GT2's course frame (x, height, z) unless a field says otherwise.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct ClassicCourse {
    /// The lap's course distance (distances wrap at it).
    pub length: i32,
    /// The section chain.
    pub sections: Vec<ClassicSection>,
    /// The sector split distances in use.
    pub splits: Vec<i32>,
    /// The grid's heading, 4096ths of a turn.
    pub grid_heading: i32,
    /// The grid slots' points.
    pub grid_slots: Vec<[i32; 3]>,
    /// The AI lines by kind 0 to 6 as stored (6 the racing line, 1 and 2 passing, 3 pit entry, 4 pit lane, 5 side
    /// selector); None: the course has no line of that kind.
    pub ai_lines: [Option<Vec<AiNode>>; 7],
    /// A dirt course (`.crsinfo` flag 4).
    pub dirt: bool,
    /// A point-to-point course (`.crsinfo` flag 0x20).
    pub point_to_point: bool,
}

/// One section of the chain.
#[derive(Codec, Clone, Debug, Default, PartialEq)]
pub struct ClassicSection {
    /// The previous section.
    pub prev: u16,
    /// The next section.
    pub next: u16,
    /// The course distance at the start plane.
    pub distance: i32,
    /// The along-track interpolation's first weight, 4.12.
    pub fa: i16,
    /// Its second weight, 4.12.
    pub fb: i16,
    /// A point of the start plane.
    pub plane_point: [i32; 3],
    /// The start plane's normal, 4.12.
    pub plane_normal: [i16; 3],
    /// The center; its high bits (above bit 21) are the vertices' origin.
    pub center: [i32; 3],
    /// The road mesh's vertices.
    pub vertices: Vec<RoadVertex>,
    /// The road mesh's faces in list order (F3, F4, G3, G4, FT3, FT4, GT3, GT4).
    pub faces: Vec<RoadFace>,
    /// The 4x4 collision grid.
    pub grid: FaceGrid,
    /// The walls.
    pub walls: Vec<Wall>,
}

/// A road vertex: 1,024 course units from the section's origin.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoadVertex {
    /// x.
    pub x: i16,
    /// z.
    pub z: i16,
    /// The height.
    pub y: i16,
}

/// A road face.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoadFace {
    /// Vertex indices (9 bits each as GT2 reads them); a triangle's fourth is the stored word's index bits, never
    /// read as a corner.
    pub v: [u16; 4],
    /// The quad flag the collision code tests.
    pub quad: bool,
    /// The surface: 0 tarmac, 1 kerb, 2 grass, 3 gravel or sand, 4 off-road, 5 dirt, 6 out of bounds.
    pub surface: u8,
    /// The car's lighting row (0 to 3).
    pub shade: u8,
    /// Zone flags (bit 1: pit lane).
    pub zone: u8,
}

/// A section's 4x4 collision grid: each cell lists faces of the section's mesh, tested in order.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct FaceGrid {
    /// x0, z0 in vertex units from the section's origin.
    pub origin: [i16; 2],
    /// Cell size shifts (x, z).
    pub shift: [i16; 2],
    /// The 16 cells (row = z, column = x), each a list of indices into the section's faces.
    pub cells: Vec<Vec<u32>>,
}

/// A wall segment: two vertices of the section's mesh and the stored normal.
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wall {
    /// The first vertex.
    pub a: u16,
    /// The second vertex.
    pub b: u16,
    /// The normal (x, z), 4.12.
    pub normal: [i16; 2],
}

/// One AI line node as stored: physics units (course units / 16, z negated).
#[derive(Codec, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AiNode {
    /// The node kind (0 straight, else a corner).
    pub kind: i32,
    /// x.
    pub x: i32,
    /// z.
    pub z: i32,
    /// The arc radius.
    pub radius: i32,
    /// The heading, 4096ths of a turn.
    pub heading: i32,
}
