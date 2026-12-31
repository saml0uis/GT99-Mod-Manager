//! A title's AI driving line: its nodes as stored, and the path they describe (straights and arcs).

use crate::format::codec::Codec;

/// A node of an AI line.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct AiNode {
    /// An arc node (GT2 type 1); otherwise a straight.
    pub arc: bool,
    /// x, z in meters (OVol's world frame).
    pub position_m: [f32; 2],
    /// The arc's radius in meters (0 for a straight).
    pub radius_m: f32,
    /// The game's raw node as stored (GT1, GT2: type, x, z, radius, angle, in the game's own frame: its z is the
    /// negation of `position_m`'s).
    pub raw: Vec<i32>,
}

/// An AI line.
#[derive(Codec, Clone, Debug, PartialEq)]
pub struct AiLine {
    /// The game's line kind (GT2: 6 racing line, 1 / 2 passing, 3 pit entry, 4 pit lane, 5 side selector).
    pub kind: u8,
    /// The line's nodes in order along the route.
    pub nodes: Vec<AiNode>,
}

/// An arc of an AI line from its node to the next, as the disc states it. The racing lines are made from these and
/// must be the same on every platform, so the sines and arcs here are the `libm` crate's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiArc {
    /// Meters; negative for a turn to the other side.
    pub radius_m: f64,
    /// The node's place on the circle, radians, in GT2's node frame (x, -z): the center is the node less the signed
    /// radius along it.
    pub radial: f64,
}

impl AiArc {
    /// The circle's center in GT2's node frame (x, -z) for a node at `a` there.
    pub fn center(&self, a: [f64; 2]) -> [f64; 2] {
        [a[0] - libm::cos(self.radial) * self.radius_m, a[1] - libm::sin(self.radial) * self.radius_m]
    }
}

impl AiLine {
    /// Each node's arc from its raw words. GT1 and GT2 store the radial itself, GT3 and GT4 half a turn from it: every
    /// one of the arcs on the four titles' discs (22,346 of racing and passing lines) ends on its next node by one
    /// of the two, but 5 of GT2's. A node without words (the parts GT3's installer cuts an arc into) goes on on the
    /// arc before it. None: a straight, or an arc the record says too little about.
    pub fn arcs(&self) -> Vec<Option<AiArc>> {
        use std::f64::consts::{PI, TAU};
        let n = self.nodes.len();
        let at = |k: usize| [f64::from(self.nodes[k % n].position_m[0]), -f64::from(self.nodes[k % n].position_m[1])];
        let mut arcs: Vec<Option<AiArc>> = self
            .nodes
            .iter()
            .map(|d| {
                let (sign, radial) = match d.raw[..] {
                    _ if !d.arc || d.radius_m == 0.0 => return None,
                    [_, _, r, h] => (f32::from_bits(r as u32), f64::from(f32::from_bits(h as u32)) + PI),
                    [_, _, _, r, h] => (r as f32, f64::from(h) / 4096.0 * TAU),
                    _ => return None,
                };
                Some(AiArc { radius_m: f64::from(d.radius_m.abs().copysign(sign)), radial })
            })
            .collect();
        // how far the arcs miss their next nodes with the headings turned by `add`
        let miss = |add: f64| -> f64 {
            let of = |(k, a): (usize, &Option<AiArc>)| {
                a.map(|a| {
                    let c = AiArc { radial: a.radial + add, ..a }.center(at(k));
                    let b = at(k + 1);
                    (libm::hypot(b[0] - c[0], b[1] - c[1]) - a.radius_m.abs()).abs()
                })
            };
            arcs.iter().enumerate().filter_map(of).sum()
        };
        if miss(PI) < miss(0.0) {
            arcs.iter_mut().flatten().for_each(|a| a.radial += PI);
        }
        for k in 1..n {
            if let (None, Some(a), true) = (arcs[k], arcs[k - 1], self.nodes[k].arc && self.nodes[k].radius_m != 0.0) {
                let (c, q, s) = (a.center(at(k - 1)), at(k), a.radius_m.signum());
                arcs[k] = Some(AiArc { radial: libm::atan2((q[1] - c[1]) * s, (q[0] - c[0]) * s), ..a });
            }
        }
        arcs
    }

    /// The line's course on the ground, x and z in meters: every node and a point each `step_m` between, on arcs and
    /// straights (a straight of 500 m goes over crests and through dips). `closed`: on to the first node again.
    pub fn path(&self, step_m: f64, closed: bool) -> Vec<[f64; 2]> {
        use std::f64::consts::TAU;
        let n = self.nodes.len();
        let at = |k: usize| [f64::from(self.nodes[k % n].position_m[0]), -f64::from(self.nodes[k % n].position_m[1])];
        let mut out = Vec::with_capacity(n);
        for (k, a) in self.arcs().iter().enumerate() {
            let (p, q) = (at(k), at(k + 1));
            out.push(p);
            if !closed && k + 1 == n {
                break;
            }
            let Some(a) = a else {
                let m = (libm::hypot(q[0] - p[0], q[1] - p[1]) / step_m).ceil().clamp(1.0, 4096.0) as usize;
                let on = |i: usize| i as f64 / m as f64;
                out.extend((1..m).map(|i| [p[0] + (q[0] - p[0]) * on(i), p[1] + (q[1] - p[1]) * on(i)]));
                continue;
            };
            let (c, s) = (a.center(p), a.radius_m.signum());
            let angle = |p: [f64; 2]| (p[1] - c[1]).atan2(p[0] - c[0]);
            let sweep = ((angle(q) - angle(p)) * s).rem_euclid(TAU);
            let m = (sweep * a.radius_m.abs() / step_m).ceil().clamp(1.0, 4096.0) as usize;
            out.extend((1..m).map(|i| {
                let t = angle(p) + s * sweep * i as f64 / m as f64;
                [c[0] + a.radius_m.abs() * t.cos(), c[1] + a.radius_m.abs() * t.sin()]
            }));
        }
        if closed && n > 1 {
            out.push(at(0));
        }
        out.into_iter().map(|p| [p[0], -p[1]]).collect()
    }
}
