//! The car's physics spec: gt-canon's `CarSpec` content in real units, cleaned to the Option rule.
//!
//! * **`None` = the title has no such value.** No zero, sentinel or "default" stands in for a missing value; a
//!   multiplier of 1.0 is stored as 1.0. Game code fills a `None` at run time (donor, rule), never the record.
//! * **Real values only:** the source's own numbers through exact unit formulas, and the player's `meta` edits.
//! * **Units are SI** (meters, kilograms, N.m, N, kg.m^2, rpm, radians, fractions). A value whose unit is not
//!   proved keeps the source's scale and says so in its name (`*_step`, `*_raw`) until it is (a kind version bump).
//! * **Lists where counts vary** (gears, curve points); fixed pairs only for front / rear (every car has two
//!   axles).
//! * The spec publishes its **tunable paths** ([`TUNABLE`]): the contract parts' operations are checked against.

use crate::format::codec::Codec;

use super::paths::Paths;

/// Front, rear.
pub type Axles<T> = [T; 2];

/// The drive layout.
#[derive(Codec, Paths, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Layout {
    /// Front engine, rear drive.
    Fr = 0,
    /// Front engine, front drive.
    Ff = 1,
    /// Four-wheel drive.
    Awd = 2,
    /// Mid engine, rear drive.
    Mr = 3,
    /// Rear engine, rear drive.
    Rr = 4,
}

/// Yaw, pitch and roll inertias, kg.m^2.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Inertia {
    /// Yaw.
    pub yaw_kgm2: Option<f64>,
    /// Pitch.
    pub pitch_kgm2: Option<f64>,
    /// Roll.
    pub roll_kgm2: Option<f64>,
}

/// Dimensions, mass and grip.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Body {
    /// Overall length, meters.
    pub length_m: Option<f64>,
    /// Overall width, meters.
    pub width_m: Option<f64>,
    /// Overall height, meters.
    pub height_m: Option<f64>,
    /// Wheelbase, meters.
    pub wheelbase_m: Option<f64>,
    /// Track width, meters.
    pub track_m: Axles<Option<f64>>,
    /// Mass, kg.
    pub mass_kg: Option<f64>,
    /// The fraction of the weight on the front axle.
    pub front_weight: Option<f64>,
    /// The collision box's length and width, meters (GT2: from the model's LOD 0 box).
    pub box_m: Option<[f64; 2]>,
    /// Inertias.
    pub inertia: Inertia,
    /// Ride height, meters.
    pub ride_height_m: Axles<Option<f64>>,
    /// The chassis' grip scale per axle (fraction).
    pub chassis_grip: Axles<Option<f64>>,
    /// The height load transfer acts at, above the ground, m (GT1 SPEC +0x5C; GT4 CHASSIS +30 with the ride
    /// heights).
    pub cg_height_m: Option<f64>,
}

/// Drag and lift.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Aero {
    /// Drag coefficient.
    pub cd: Option<f64>,
    /// Lift coefficient per axle.
    pub cl: Axles<Option<f64>>,
    /// Frontal area, m^2.
    pub frontal_area_m2: Option<f64>,
}

/// One turbo boost stage.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct BoostStage {
    /// Engine speed where the stage peaks, rpm.
    pub rpm: f64,
    /// Boost as a torque multiplier minus 1 (0.5 = half again the torque; GT2 states no bar).
    pub boost: f64,
    /// How fast boost builds toward the stage, per second (GT2 spec 0x17A / 0x17D).
    pub lag_rate_ps: f64,
    /// The shape kind (GT2: 0 parabola).
    pub shape_raw: u8,
}

/// The turbo.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Turbo {
    /// The boost gauge's maximum, as the stages' `boost` (a torque multiplier minus 1; the dial has ticks only).
    pub gauge_max: Option<f64>,
    /// The boost stages.
    pub stages: Vec<BoostStage>,
}

/// The maker's quoted figures (catalog and spec sheet), not the physics curve.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Rated {
    /// Peak power, W.
    pub power_w: Option<f64>,
    /// Its engine speed, rpm.
    pub power_rpm: Option<f64>,
    /// Peak torque, N.m.
    pub torque_nm: Option<f64>,
    /// Its engine speed, rpm.
    pub torque_rpm: Option<f64>,
    /// Displacement, cm^3.
    pub displacement_cc: Option<f64>,
}

/// The engine.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Engine {
    /// Idle speed, rpm.
    pub idle_rpm: Option<f64>,
    /// Redline, rpm.
    pub redline_rpm: Option<f64>,
    /// Rev limit, rpm.
    pub rev_limit_rpm: Option<f64>,
    /// Torque curve: (rpm, N.m), the points the curve uses.
    pub torque_curve: Option<Vec<[f64; 2]>>,
    /// Engine drag torque at the curve's last point, N.m (GT3: linear in engine speed, `raw x 0.98 x omega /
    /// omega_last`).
    pub drag_nm: Option<f64>,
    /// The engine speed the automatic and the shift light shift at, rpm (GT4 ENGINE +80 x 100).
    pub shift_rpm: Option<f64>,
    /// The power multiplier (GT2: opponents' power).
    pub power_multiplier: Option<f64>,
    /// The turbo kit's power at low rpm (fraction).
    pub turbo_low_rpm_power: Option<f64>,
    /// The turbo (None: the title says nothing; a car with no turbo has `gauge_max` 0).
    pub turbo: Option<Turbo>,
    /// The maker's figures.
    pub rated: Rated,
}

/// The clutch.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Clutch {
    /// Engine and clutch inertia, kg.m^2.
    pub inertia_kgm2: Option<f64>,
    /// Release speed, rpm.
    pub release_rpm: Option<f64>,
    /// The engine speed the clutch engages at, rpm (GT4 ENGINE +83 x 10).
    pub engage_rpm: Option<f64>,
    /// The torque the clutch carries while it slips in a shift, N.m (GT1 SPEC +0x8B, GT2 car+0x420).
    pub torque_nm: Option<f64>,
    /// GT2's clutch kind byte.
    pub kind_raw: Option<u8>,
}

/// The gearbox.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Gearbox {
    /// Forward gear ratios, first gear first (only the real gears).
    pub ratios: Option<Vec<f64>>,
    /// Reverse ratio.
    pub reverse: Option<f64>,
    /// Final drive ratio.
    pub final_drive: Option<f64>,
    /// Ratios set from a top-speed level (a close / adjustable box).
    pub adjustable: Option<bool>,
    /// The auto level, km/h.
    pub auto_level_kmh: Option<f64>,
    /// The top-speed setting an adjustable box offers, km/h: min, max, default.
    pub top_speed_kmh: Option<[f64; 3]>,
    /// The clutch.
    pub clutch: Clutch,
}

/// The drivetrain.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Drivetrain {
    /// The layout.
    pub layout: Option<Layout>,
    /// GT2's 4WD mode 0..4 (its meaning not proved; `None` on a two-wheel-drive car).
    pub awd_mode_raw: Option<u8>,
    /// The 4WD front torque split (fraction).
    pub center_split: Option<f64>,
    /// Per wheel, kg.m^2.
    pub wheel_inertia_kgm2: Axles<Option<f64>>,
    /// Before the final drive, kg.m^2.
    pub drive_inertia_kgm2: Axles<Option<f64>>,
}

/// A differential (unit of the steps not proved).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Diff {
    /// The kind code (GT2: the race overlay's letter index).
    pub kind_raw: i8,
    /// Initial torque step.
    pub initial_step: u8,
    /// Locking under acceleration, step.
    pub accel_step: u8,
    /// Locking under deceleration, step.
    pub decel_step: u8,
}

/// Brakes.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Brakes {
    /// Brake torque, N.m.
    pub torque_nm: Axles<Option<f64>>,
    /// Handbrake torque, N.m.
    pub handbrake_nm: Option<f64>,
    /// The brake controller's gain per axle.
    pub controller_gain: Axles<Option<f64>>,
}

/// A steering speed band.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct SteerBand {
    /// The band's speed (GT2's byte; unit not proved).
    pub speed_raw: u8,
    /// The steering angle in the band, radians.
    pub angle_rad: f64,
}

/// Steering.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Steering {
    /// Maximum steering angle, radians.
    pub max_angle_rad: Option<f64>,
    /// GT2's second steering angle, radians.
    pub angle_b_rad: Option<f64>,
    /// How fast the wheels can turn, rad/s (GT1 SPEC +0x118, GT2 the same field: degrees/s x 10).
    pub rate_limit_radps: Option<f64>,
    /// The speed bands.
    pub bands: Option<Vec<SteerBand>>,
}

/// A damper's force at two stroke speeds.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Damper {
    /// The low stroke speed, m/s.
    pub low_speed_mps: f64,
    /// Force at it, N.
    pub low_force_n: f64,
    /// The high stroke speed, m/s.
    pub high_speed_mps: f64,
    /// Force at it, N.
    pub high_force_n: f64,
}

/// One axle's suspension.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Axle {
    /// GT2's spring map position (10..255; the map to N/m is a table in the game).
    pub spring_index: Option<u8>,
    /// The spring rate, N/m (GT1 and GT4 store it; GT2 maps `spring_index` through its table).
    pub spring_npm: Option<f64>,
    /// Stabilizer setting (step; unit not proved).
    pub stabilizer_step: Option<u8>,
    /// Bump rubber (step; unit not proved).
    pub bump_rubber_step: Option<u8>,
    /// Unsprung mass per wheel, kg.
    pub unsprung_kg: Option<f64>,
    /// Bound (compression) damper.
    pub bound: Option<Damper>,
    /// Rebound damper.
    pub rebound: Option<Damper>,
    /// The damper speed scale (fraction).
    pub damper_speed_scale: Option<f64>,
    /// Static camber, radians.
    pub camber_rad: Option<f64>,
    /// Static toe, radians, positive = toe-in (GT2: (v - 128) x 2 pi / 4096, 128 a real zero).
    pub toe_rad: Option<f64>,
    /// Bump travel, meters.
    pub bump_travel_m: Option<f64>,
    /// Droop travel, meters.
    pub droop_travel_m: Option<f64>,
}

/// A tire size.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct TireSize {
    /// Section width, meters.
    pub width_m: Option<f64>,
    /// Sidewall height over width.
    pub aspect: Option<f64>,
    /// Rim diameter, meters.
    pub rim_m: Option<f64>,
}

/// A curve: the points it uses.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Curve {
    /// (x, y) points.
    pub points: Vec<[f64; 2]>,
}

/// A slip-ratio curve: (slip ratio, force, lateral cap).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct SlipCurve {
    /// The points.
    pub points: Vec<[f64; 3]>,
}

/// A tire compound (normalized: y 1.0 = GT2's 200; angles radians; slip ratio 1.0 = 255).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Compound {
    /// The grip factor.
    pub grip: Option<f64>,
    /// Lateral force over slip angle.
    pub lateral: Option<Curve>,
    /// Slip-ratio curves: drive, brake.
    pub slip: Option<[SlipCurve; 2]>,
    /// Load curve (x in GT2's load byte: unit not proved).
    pub load: Option<Curve>,
    /// Camber curve.
    pub camber: Option<Curve>,
    /// The extra sideways force against sideways speed: x km/h, y coefficient (GT1 +0xFC / +0x109 with +0x8C /
    /// +0x8D; times the surface, the wheel load and `side_slide_factor`).
    pub side_slide: Option<Curve>,
    /// The side-slide force's factor against slip ratio: x slip ratio, y fraction (GT1 +0x15E..+0x175).
    pub side_slide_factor: Option<Curve>,
}

/// One axle's tires.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Tire {
    /// The size.
    pub size: TireSize,
    /// The radius, meters (stored by GT3 and GT4; GT1 and GT2 give it from the size).
    pub radius_m: Option<f64>,
    /// The compound.
    pub compound: Option<Compound>,
}

/// Traction and stability control.
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Assists {
    /// Traction control level (GT2's stock setting).
    pub tcs_level: Option<u8>,
    /// Traction control gain (GT2: v / 10).
    pub tcs_gain: Option<f64>,
    /// How much traction control eases with steering (GT2: v / 100).
    pub tcs_steer_relief: Option<f64>,
    /// Stability control gain (GT2: v / 100).
    pub asc_gain: Option<f64>,
    /// Stability control threshold (GT2: v / 100).
    pub asc_threshold: Option<f64>,
}

/// What the physics reads for the stock car.
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct CarSpec {
    /// Dimensions, mass, inertias, grip.
    pub body: Body,
    /// Drag and lift.
    pub aero: Aero,
    /// The engine.
    pub engine: Engine,
    /// The gearbox and clutch.
    pub gearbox: Gearbox,
    /// The drivetrain.
    pub drivetrain: Drivetrain,
    /// Differentials, front and rear.
    pub diffs: Axles<Option<Diff>>,
    /// Brakes.
    pub brakes: Brakes,
    /// Steering.
    pub steering: Steering,
    /// Suspension, front and rear.
    pub axles: Axles<Axle>,
    /// Tires, front and rear.
    pub tires: Axles<Tire>,
    /// Grip per surface class (fractions; GT2's eight classes).
    pub surface_grip: Option<[f64; 8]>,
    /// Traction and stability control.
    pub assists: Option<Assists>,
}

/// A tunable path's value type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathType {
    /// A number.
    Number,
    /// A curve of (x, y) points.
    Curve,
    /// A list of numbers.
    List,
}

/// The spec's tunable paths: (path, type, unit). The contract part operations are checked against; a new
/// physical input is one more entry here plus the physics that reads it.
pub const TUNABLE: &[(&str, PathType, &str)] = &[
    ("body.mass_kg", PathType::Number, "kg"),
    ("body.front_weight", PathType::Number, ""),
    ("body.track_m.0", PathType::Number, "m"),
    ("body.track_m.1", PathType::Number, "m"),
    ("body.inertia.yaw_kgm2", PathType::Number, "kg.m^2"),
    ("body.inertia.pitch_kgm2", PathType::Number, "kg.m^2"),
    ("body.inertia.roll_kgm2", PathType::Number, "kg.m^2"),
    ("body.ride_height_m.0", PathType::Number, "m"),
    ("body.ride_height_m.1", PathType::Number, "m"),
    ("body.chassis_grip.0", PathType::Number, ""),
    ("body.chassis_grip.1", PathType::Number, ""),
    ("aero.cd", PathType::Number, ""),
    ("aero.cl.0", PathType::Number, ""),
    ("aero.cl.1", PathType::Number, ""),
    ("engine.torque_curve", PathType::Curve, "rpm, N.m"),
    ("engine.redline_rpm", PathType::Number, "rpm"),
    ("engine.rev_limit_rpm", PathType::Number, "rpm"),
    ("engine.drag_nm", PathType::Number, "N.m"),
    ("engine.power_multiplier", PathType::Number, ""),
    ("engine.turbo.gauge_max", PathType::Number, ""),
    ("gearbox.ratios", PathType::List, ""),
    ("gearbox.final_drive", PathType::Number, ""),
    ("gearbox.clutch.inertia_kgm2", PathType::Number, "kg.m^2"),
    ("gearbox.clutch.torque_nm", PathType::Number, "N.m"),
    ("drivetrain.center_split", PathType::Number, ""),
    ("brakes.torque_nm.0", PathType::Number, "N.m"),
    ("brakes.torque_nm.1", PathType::Number, "N.m"),
    ("steering.max_angle_rad", PathType::Number, "rad"),
    ("steering.rate_limit_radps", PathType::Number, "rad/s"),
    ("body.cg_height_m", PathType::Number, "m"),
    ("axles.0.spring_npm", PathType::Number, "N/m"),
    ("axles.1.spring_npm", PathType::Number, "N/m"),
    ("axles.0.toe_rad", PathType::Number, "rad"),
    ("axles.1.toe_rad", PathType::Number, "rad"),
    ("axles.0.camber_rad", PathType::Number, "rad"),
    ("axles.1.camber_rad", PathType::Number, "rad"),
    ("axles.0.bump_travel_m", PathType::Number, "m"),
    ("axles.1.bump_travel_m", PathType::Number, "m"),
    ("tires.0.compound.grip", PathType::Number, ""),
    ("tires.1.compound.grip", PathType::Number, ""),
];

/// Whether `path` is a tunable path.
pub fn tunable(path: &str) -> Option<(PathType, &'static str)> {
    TUNABLE.iter().find(|t| t.0 == path).map(|t| (t.1, t.2))
}

/// The spec's headline values as (name, value, unit), sorted by name (the rim as a radius, half the stored
/// diameter): a short, stable list to compare two cars' specs by.
pub fn values_of(s: &CarSpec) -> Vec<(String, f64, String)> {
    let mut out = Vec::new();
    let mut add = |n: &str, v: Option<f64>, u: &str| {
        if let Some(v) = v {
            out.push((n.to_string(), v, u.to_string()));
        }
    };
    add("mass", s.body.mass_kg, "kg");
    add("length", s.body.length_m, "m");
    add("width", s.body.width_m, "m");
    add("height", s.body.height_m, "m");
    add("wheelbase", s.body.wheelbase_m, "m");
    add("track_front", s.body.track_m[0], "m");
    add("track_rear", s.body.track_m[1], "m");
    add("front_weight", s.body.front_weight, "");
    add("final_drive", s.gearbox.final_drive, "");
    add("power", s.engine.rated.power_w, "W");
    add("torque", s.engine.rated.torque_nm, "N m");
    add("tire_radius_front", s.tires[0].radius_m, "m");
    add("tire_radius_rear", s.tires[1].radius_m, "m");
    add("tire_width_front", s.tires[0].size.width_m, "m");
    add("tire_width_rear", s.tires[1].size.width_m, "m");
    add("tire_rim_radius_front", s.tires[0].size.rim_m.map(|d| d / 2.0), "m");
    add("tire_rim_radius_rear", s.tires[1].size.rim_m.map(|d| d / 2.0), "m");
    out.sort_by(|x, y| x.0.cmp(&y.0));
    out
}

#[cfg(test)]
mod tests;
