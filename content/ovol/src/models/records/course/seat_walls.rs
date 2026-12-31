//! Seating a course's walls on its road: each wall's foot is moved to the height of the road beside it.

use super::Physics;

/// How far from a wall's foot its road may lie, meters across ([`Physics::seat_walls`]).
const WALL_ROAD_M: f64 = 3.0;
/// A wall's foot this close to its road's height stays where the disc has it, meters.
const WALL_FOOT_M: f64 = 1.0;
/// The road a wall's foot belongs to is no farther above or below it than this, meters: less than the height of a
/// bridge.
const WALL_LEVEL_M: f64 = 5.5;

impl Physics {
    /// Whether the last route section runs over the lap line on to the first one's start, which is past it (Le Mans):
    /// the sections are linked in a ring and the two starts are as far apart as their distances along the lap say. A
    /// circuit however long that section is. (The first section at or before the lap line says nothing either way.)
    pub fn last_section_closes(&self) -> bool {
        let (Some(a), Some(b)) = (self.sections.first(), self.sections.last()) else { return false };
        let gap = f64::from(a.plane_point[0] - b.plane_point[0]).hypot(f64::from(a.plane_point[2] - b.plane_point[2]));
        let along = self.length_m - b.start_m + a.start_m;
        let over = self.sections.len() > 2 && b.next == 0 && a.start_m > 0.0 && b.start_m > a.start_m;
        over && (0.9 * along..=1.02 * along + 1.0).contains(&gap)
    }

    /// Puts the walls' feet on the road beside them, and says how many feet moved. A course's walls reach a car near
    /// their feet's height only (`Wall`), as a course has roads over roads; GT3's Seattle stores the feet
    /// of 2.2 km of its walls up to 4.6 m over the road, and a few others some meters off, so cars drove through. Only
    /// a foot [`WALL_FOOT_M`] to [`WALL_LEVEL_M`] off the height of the nearest level of the road within
    /// [`WALL_ROAD_M`] moves; the same point always goes to the same height, so walls that meet still do.
    pub fn seat_walls(&mut self) -> usize {
        let reach = WALL_ROAD_M / self.unit_m;
        let points: Vec<[f64; 3]> = self.road_points.iter().map(|p| p.map(f64::from)).collect();
        let road: Vec<[[f64; 3]; 3]> = self
            .road_tris
            .iter()
            .filter_map(|t| match t.map(|k| points.get(k as usize)) {
                [Some(a), Some(b), Some(c)] => Some([*a, *b, *c]),
                _ => None,
            })
            .collect();
        let mut seats: std::collections::BTreeMap<[i32; 3], i32> = std::collections::BTreeMap::new();
        let mut moved = 0;
        for w in &mut self.walls {
            for foot in [&mut w.a, &mut w.b] {
                let y = *seats.entry(*foot).or_insert_with(|| {
                    let p = foot.map(f64::from);
                    let off = road
                        .iter()
                        .filter_map(|t| height_beside(t, p[0], p[2], reach))
                        .map(|h| h - p[1])
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                    match off {
                        Some(d) if (WALL_FOOT_M..=WALL_LEVEL_M).contains(&(d.abs() * self.unit_m)) => {
                            (p[1] + d).round() as i32
                        }
                        _ => foot[1],
                    }
                });
                moved += usize::from(y != foot[1]);
                foot[1] = y;
            }
        }
        moved
    }
}

/// The height of triangle `t` (x, height, z) at its point nearest to `x`, `z` across, if that is within `reach`.
pub(super) fn height_beside(t: &[[f64; 3]; 3], x: f64, z: f64, reach: f64) -> Option<f64> {
    let out = |k: usize, v: f64| {
        v < t[0][k].min(t[1][k]).min(t[2][k]) - reach || v > t[0][k].max(t[1][k]).max(t[2][k]) + reach
    };
    if out(0, x) || out(2, z) {
        return None;
    }
    let [a, b, c] = t;
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() > 1e-9 {
        let l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        let l3 = 1.0 - l1 - l2;
        if l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0 {
            return Some(l1 * a[1] + l2 * b[1] + l3 * c[1]);
        }
    }
    // outside: the nearest point of the three edges
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .map(|(p, q)| {
            let (dx, dz) = (q[0] - p[0], q[2] - p[2]);
            let l = dx * dx + dz * dz;
            let k = if l > 0.0 { (((x - p[0]) * dx + (z - p[2]) * dz) / l).clamp(0.0, 1.0) } else { 0.0 };
            let (ex, ez) = (p[0] + dx * k - x, p[2] + dz * k - z);
            (ex * ex + ez * ez, p[1] + (q[1] - p[1]) * k)
        })
        .min_by(|m, n| m.0.total_cmp(&n.0))
        .filter(|m| m.0 <= reach * reach)
        .map(|m| m.1)
}
