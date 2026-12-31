//! A course's lights, fog, lamps and time of day.

use crate::format::codec::Codec;

use super::super::paths::Paths;
use super::{Course, Reflection};

/// A course's time of day.
#[derive(Codec, Paths, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeOfDay {
    Day,
    Dusk,
    Night,
}

impl TimeOfDay {
    /// The time of day a GT1 or GT2 course's reflection image stands for (GT2 picks the image by it).
    pub(crate) fn of_reflection(r: Reflection) -> TimeOfDay {
        match r {
            Reflection::Day => TimeOfDay::Day,
            Reflection::Dusk => TimeOfDay::Dusk,
            Reflection::Night => TimeOfDay::Night,
        }
    }

    /// The course's time of day: [`Course::time`], else its scene's reflection image (GT1, GT2); None when the
    /// record says neither.
    pub fn of_course(c: &Course) -> Option<TimeOfDay> {
        c.time
            .or_else(|| c.scene.as_ref().map(|s| TimeOfDay::of_reflection(s.reflection)))
    }

    /// GT3's rule (`Env0` +0x10 flags, as GT3 picks the cars' model set): 0x80000 dusk (checked first: Laguna Seca
    /// sets both), else 0x8000 night, else day.
    pub fn gt3(flags: u32) -> TimeOfDay {
        if flags & 0x80000 != 0 {
            TimeOfDay::Dusk
        } else if flags & 0x8000 != 0 {
            TimeOfDay::Night
        } else {
            TimeOfDay::Day
        }
    }

    /// GT4's rule (GT4 stores no time of day): `sun` is car light 0's direction as stored
    /// (`Env0` +0xD0), `flags` `Env0` +0x10. No sun (a direction shorter than 0.5 or not above the horizon): night;
    /// the lamps lit (bit 15) and the sun under 23 degrees: dusk; else day.
    pub fn gt4(sun: [f32; 3], flags: u32) -> TimeOfDay {
        let n = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
        if !(n > 0.5 && sun[1] > 0.0) {
            return TimeOfDay::Night;
        }
        let elevation = (sun[1] / n).clamp(-1.0, 1.0).asin().to_degrees();
        if flags & 0x8000 != 0 && elevation < 23.0 {
            TimeOfDay::Dusk
        } else {
            TimeOfDay::Day
        }
    }
}

/// A light as the game hands it to its renderer: a direction and three colors (GT4 renderer parameters 13 / 0 / 1 /
/// 4).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    /// Toward the light (x, y, z).
    pub toward: [f32; 3],
    /// The three colors (r, g, b, a), in the renderer's parameter order 0, 1, 4.
    pub colors: [[f32; 4]; 3],
    /// The course turns it on (Env0 flags: car light k bit k, scene light i bit 11 + i). Course version 2.
    pub on: bool,
}

/// A fog block (GT4: one reader form, 00397DA0).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Fog {
    /// The fog color (r, g, b).
    pub color: [f32; 3],
    /// The two terms the game hands on with it (GT4 +0x10, +0x14; their law is the renderer's, not traced).
    pub terms: [f32; 2],
}

/// A course lamp that lights nearby cars (GT4 RNW4 table 4).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct Lamp {
    /// Its kind: an index into `lamp_kinds` (and `car_lights` for its colors).
    pub kind: u8,
    /// Position, meters.
    pub position_m: [f32; 3],
    /// The axis its cone opens around.
    pub axis: [f32; 3],
    /// Dimmed with distance by its kind's attenuation (GT4 +0x1C 1.0); else added at full strength.
    pub distance_law: bool,
}

/// How a kind of course lamp lights a car (GT4 Env0 +0x11C + 0x80 k, 0038E7C8).
#[derive(Codec, Paths, Clone, Copy, Debug, Default, PartialEq)]
pub struct LampKind {
    /// The cone's half angle, radians (pi: all round, no cone test).
    pub cone_rad: f32,
    /// The falloff exponent toward the cone's edge.
    pub falloff: f32,
    /// Attenuation `1 / (a0 + a1 d + a2 d^2)`, d in meters: (a0, a1, a2).
    pub attenuation: [f32; 3],
}

/// The course's lighting (GT3, GT4).
#[derive(Codec, Paths, Clone, Debug, Default, PartialEq)]
pub struct Lighting {
    /// The lights on the cars (GT3 / GT4 Env0 blocks +0xD0 + 0x80 k, on by flags bits 0..3), all four in place
    /// (lamps index them by kind).
    pub car_lights: Vec<Light>,
    /// The scene lights, what lights the course's lit meshes (GT3 / GT4 Env0 +0xAD0 + 0x50 i, on by flags bits
    /// 11..14), all four in place.
    pub scene_lights: Vec<Light>,
    /// The fog.
    pub fog: Option<Fog>,
    /// The fog in the reflection pass.
    pub reflection_fog: Option<Fog>,
    /// The car shadow's color (r, g, b, a; GT4 Env0 +0xA60..+0xA6C).
    pub shadow_color: Option<[f32; 4]>,
    /// The lamp kinds.
    pub lamp_kinds: Vec<LampKind>,
    /// The lamps.
    pub lamps: Vec<Lamp>,
}
