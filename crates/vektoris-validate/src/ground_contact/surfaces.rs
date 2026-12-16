//! Vertical-line queries on object surfaces, shared by the sunk and hanging rules.

use std::ops::RangeInclusive;

use vektoris_core::glam::Vec3;

use super::{TIE_EPSILON_M, TOLERANCE_M};
use crate::world::ObjectGeometry;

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

/// Overlaps in plan view smaller than this (m²) are not contact.
const MIN_OVERLAP_AREA_M2: f32 = 1e-7;

/// Whether the top of `lower` touches the underside of `upper`: an up-facing triangle of
/// `lower` and a down-facing triangle of `upper` overlap in plan view (area above
/// [`MIN_OVERLAP_AREA_M2`]), and their heights differ by at most the tolerance at a corner of
/// the overlap, which lies within the top 0.02 m of `lower` or the bottom 0.02 m of `upper`.
/// This compares areas, so narrow rods and crossing beams count, which a test of vertices
/// would miss. Cost is bounded by the triangles near the contact height of overlapping pairs.
pub(super) fn touches(lower: &ObjectGeometry, upper: &ObjectGeometry) -> bool {
    let (Some(lb), Some(ub)) = (lower.bounds, upper.bounds) else {
        return false;
    };
    let reach = TOLERANCE_M + TIE_EPSILON_M;
    if lb.max.x < ub.min.x
        || ub.max.x < lb.min.x
        || lb.max.z < ub.min.z
        || ub.max.z < lb.min.z
        || lb.max.y < ub.min.y - reach
        || ub.max.y < lb.min.y - reach
    {
        return false;
    }
    let top = [lb.max.y - TOLERANCE_M, lb.max.y];
    let bottom = [ub.min.y, ub.min.y + TOLERANCE_M];
    [top, bottom].into_iter().any(|band| {
        let ups = band_triangles(lower, Facing::Up, band, reach);
        let downs = band_triangles(upper, Facing::Down, band, reach);
        ups.iter()
            .any(|a| downs.iter().any(|b| triangles_touch(a, b, band, reach)))
    })
}

/// Triangles of `o` that face `facing` and reach into `band` (heights `[low, high]`, widened
/// by `reach`). Edge-on triangles are dropped.
fn band_triangles(
    o: &ObjectGeometry,
    facing: Facing,
    band: [f32; 2],
    reach: f32,
) -> Vec<[Vec3; 3]> {
    o.parts
        .iter()
        .flat_map(|p| p.triangles())
        .filter(|t| {
            let ny = (t[1] - t[0]).cross(t[2] - t[0]).y;
            let faces = match facing {
                Facing::Up => ny > 1e-12,
                Facing::Down => ny < -1e-12,
            };
            faces
                && t.iter().any(|v| v.y >= band[0] - reach)
                && t.iter().any(|v| v.y <= band[1] + reach)
        })
        .collect()
}

/// Height of the plane of `t` at `(x, z)`; `t` must not be edge-on.
fn plane_height(t: &[Vec3; 3], x: f32, z: f32) -> f32 {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    t[0].y - (n.x * (x - t[0].x) + n.z * (z - t[0].z)) / n.y
}

/// Whether triangles `a` and `b` overlap in plan view and are within `reach` in height at a
/// corner of the overlap that lies in `band` on at least one of them.
fn triangles_touch(a: &[Vec3; 3], b: &[Vec3; 3], band: [f32; 2], reach: f32) -> bool {
    let overlap = plan_overlap(a, b);
    if polygon_area(&overlap) <= MIN_OVERLAP_AREA_M2 {
        return false;
    }
    let in_band = |y: f32| y >= band[0] - TIE_EPSILON_M && y <= band[1] + TIE_EPSILON_M;
    overlap.iter().any(|v| {
        let (ya, yb) = (plane_height(a, v[0], v[1]), plane_height(b, v[0], v[1]));
        (ya - yb).abs() <= reach && (in_band(ya) || in_band(yb))
    })
}

/// The polygon `a` ∩ `b` in the x-z plane (Sutherland-Hodgman clip of `a` by `b`).
fn plan_overlap(a: &[Vec3; 3], b: &[Vec3; 3]) -> Vec<[f32; 2]> {
    let mut poly: Vec<[f32; 2]> = a.iter().map(|v| [v.x, v.z]).collect();
    let orientation =
        ((b[1].x - b[0].x) * (b[2].z - b[0].z) - (b[1].z - b[0].z) * (b[2].x - b[0].x)).signum();
    for i in 0..3 {
        let (p, q) = (b[i], b[(i + 1) % 3]);
        let side =
            |v: [f32; 2]| orientation * ((q.x - p.x) * (v[1] - p.z) - (q.z - p.z) * (v[0] - p.x));
        let mut clipped = Vec::with_capacity(poly.len() + 1);
        for j in 0..poly.len() {
            let (u, v) = (poly[j], poly[(j + 1) % poly.len()]);
            let (du, dv) = (side(u), side(v));
            if du >= 0.0 {
                clipped.push(u);
            }
            if (du > 0.0 && dv < 0.0) || (du < 0.0 && dv > 0.0) {
                let f = du / (du - dv);
                clipped.push([u[0] + (v[0] - u[0]) * f, u[1] + (v[1] - u[1]) * f]);
            }
        }
        poly = clipped;
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

/// Area of a simple polygon given by its corners, 0 for fewer than three.
fn polygon_area(poly: &[[f32; 2]]) -> f32 {
    let doubled: f32 = (0..poly.len())
        .map(|j| {
            let (u, v) = (poly[j], poly[(j + 1) % poly.len()]);
            u[0] * v[1] - u[1] * v[0]
        })
        .sum();
    doubled.abs() / 2.0
}
