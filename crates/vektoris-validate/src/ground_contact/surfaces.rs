//! Vertical-line queries on object surfaces, shared by the sunk and hanging rules.

use std::ops::RangeInclusive;

use vektoris_core::glam::Vec3;

use super::{TIE_EPSILON_M, TOLERANCE_M};
use crate::world::ObjectGeometry;

/// At most this many rim points are checked per object, so cost stays bounded on large meshes.
const MAX_RIM_POINTS: usize = 256;

/// Which side of an object's surface a crossing lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Facing {
    /// The surface normal points up (a top face).
    Up,
    /// The surface normal points down (an underside).
    Down,
}

/// One crossing of a vertical line with an object's surface.
#[derive(Debug, Clone, Copy)]
pub(super) struct Crossing {
    /// Height of the crossing, metres.
    pub y: f32,
    /// Whether the surface there faces up or down.
    pub facing: Facing,
}

/// Crossings of the vertical line at `(x, z)` with `o`, ascending by height. Only triangles
/// that reach into `y_range` are considered. Triangles seen edge-on are ignored.
pub(super) fn crossings(
    o: &ObjectGeometry,
    x: f32,
    z: f32,
    y_range: &RangeInclusive<f32>,
) -> Vec<Crossing> {
    let (px, pz) = (f64::from(x), f64::from(z));
    let mut out: Vec<Crossing> = Vec::new();
    for part in &o.parts {
        let b = part.bounds();
        if x < b.min.x || x > b.max.x || z < b.min.z || z > b.max.z {
            continue;
        }
        for t in part.triangles() {
            let low = t[0].y.min(t[1].y).min(t[2].y);
            let high = t[0].y.max(t[1].y).max(t[2].y);
            if high < *y_range.start() || low > *y_range.end() {
                continue;
            }
            if let Some(c) = triangle_crossing(&t, px, pz) {
                out.push(c);
            }
        }
    }
    out.sort_by(|a, b| {
        a.y.total_cmp(&b.y)
            .then((a.facing as u8).cmp(&(b.facing as u8)))
    });
    out.dedup_by(|a, b| (a.y - b.y).abs() < TIE_EPSILON_M && a.facing == b.facing);
    out
}

/// The crossing of the vertical line at `(x, z)` with triangle `t`, if the line hits it.
fn triangle_crossing(t: &[Vec3; 3], x: f64, z: f64) -> Option<Crossing> {
    let p = t.map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)]);
    let edge = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
    let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
    let sum = w[0] + w[1] + w[2];
    if sum.abs() < 1e-14 {
        return None;
    }
    let l = w.map(|v| v / sum);
    if l.iter().any(|v| *v < -1e-9) {
        return None;
    }
    let y = l[0] * p[0][1] + l[1] * p[1][1] + l[2] * p[2][1];
    // The x-z orientation of a triangle is opposite to the sign of its +Y normal.
    let facing = if sum < 0.0 { Facing::Up } else { Facing::Down };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "heights are f32 in the world"
    )]
    Some(Crossing {
        y: y as f32,
        facing,
    })
}

/// Points on the surface of `o` within 0.02 m of its top (`top`) or bottom, moved 1 mm
/// towards the object's centre so they lie on the inside of rims. At most
/// [`MAX_RIM_POINTS`] points, evenly strided, in mesh order.
pub(super) fn rim_points(o: &ObjectGeometry, top: bool) -> Vec<Vec3> {
    let Some(b) = o.bounds else {
        return Vec::new();
    };
    let near = |v: &Vec3| {
        if top {
            v.y >= b.max.y - TOLERANCE_M
        } else {
            v.y <= b.min.y + TOLERANCE_M
        }
    };
    let centre = (b.min + b.max) / 2.0;
    let mut points = Vec::new();
    for t in o.parts.iter().flat_map(|p| p.triangles()) {
        if t.iter().all(near) {
            points.push((t[0] + t[1] + t[2]) / 3.0);
        }
        for v in t.into_iter().filter(near) {
            let inward = Vec3::new(centre.x - v.x, 0.0, centre.z - v.z).normalize_or_zero();
            points.push(v + inward * 1e-3);
        }
    }
    let stride = points.len().div_ceil(MAX_RIM_POINTS).max(1);
    points.into_iter().step_by(stride).collect()
}

/// Whether a surface of `o` that faces `facing` lies within the tolerance (vertically) of
/// one of `points`.
pub(super) fn meets(points: &[Vec3], o: &ObjectGeometry, facing: Facing) -> bool {
    let Some(b) = o.bounds else {
        return false;
    };
    let reach = TOLERANCE_M + TIE_EPSILON_M;
    points.iter().any(|p| {
        p.y >= b.min.y - reach
            && p.y <= b.max.y + reach
            && crossings(o, p.x, p.z, &(p.y - reach..=p.y + reach))
                .iter()
                .any(|c| c.facing == facing && (c.y - p.y).abs() <= reach)
    })
}
