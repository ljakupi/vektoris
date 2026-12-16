//! Surface queries shared by the sunk and hanging rules: vertical-line crossings with an
//! object (`crossings`) and contact between the top of one object and the underside of
//! another (`touches`).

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

/// Crossings of the vertical line at `(x, z)` with `o`, ascending by height. Triangles seen
/// edge-on are ignored.
pub(super) fn crossings(o: &ObjectGeometry, x: f32, z: f32) -> Vec<Crossing> {
    let (px, pz) = (f64::from(x), f64::from(z));
    let mut out: Vec<Crossing> = Vec::new();
    for part in &o.parts {
        let b = part.bounds();
        if x < b.min.x || x > b.max.x || z < b.min.z || z > b.max.z {
            continue;
        }
        for t in part.triangles() {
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

/// Overlaps in plan view narrower than this (m, mean width: area over the longest corner
/// distance) are not contact. Objects that share only an edge overlap by slivers a few f32
/// steps wide (4e-6 m at 50 m from the origin, a few 1e-5 m at several hundred metres),
/// however long they are; 1e-4 m is a factor of 10 above the first and below the second.
/// The width is measured per pair of triangles, so a round part whose cap is a fan of thin
/// wedges (a cylinder cap has 32, about 0.5 mm wide on a 1 cm rod) can fall under it: round
/// wires of 3 mm or less can be missed (measured: 2 mm always, 3 mm in some placements, 4 mm
/// never). A larger limit would miss thicker rods.
const MIN_OVERLAP_WIDTH_M: f64 = 1e-4;

/// Whether the top of `lower` touches the underside of `upper`: an up-facing triangle of
/// `lower` and a down-facing triangle of `upper` overlap in plan view (wider than
/// [`MIN_OVERLAP_WIDTH_M`]), and their heights differ by at most the tolerance somewhere in
/// the overlap, at a height within the top 0.02 m of `lower` or the bottom 0.02 m of `upper`.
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

/// A corner of the plan-view overlap of two triangles: `x`, `z`, then the height of the
/// first and of the second triangle's plane there. All four vary linearly over the overlap.
type Corner = [f32; 4];

/// Whether triangles `a` and `b` overlap in plan view and touch there: somewhere in the
/// overlap their heights differ by at most `reach`, and the height of `a` or of `b` is in
/// `band`.
///
/// Both heights are linear over the overlap, so each condition is a half-plane and the places
/// that satisfy all of them form a convex polygon. We clip the overlap by them in turn (once
/// with the band applied to `a`, once to `b`) and the triangles touch if something is left.
/// The method has no sampling gaps: it also finds a sloped crossing whose touching line
/// lies inside the overlap, and it checks the band where the surfaces touch, not at some
/// other corner.
fn triangles_touch(a: &[Vec3; 3], b: &[Vec3; 3], band: [f32; 2], reach: f32) -> bool {
    let overlap = plan_overlap(a, b);
    let plan: Vec<[f32; 2]> = overlap.iter().map(|c| [c[0], c[1]]).collect();
    if polygon_width(&plan) <= MIN_OVERLAP_WIDTH_M {
        return false;
    }
    let slack = TIE_EPSILON_M;
    [2, 3].into_iter().any(|banded| {
        let mut poly = overlap.clone();
        let constraints: [&dyn Fn(&Corner) -> f32; 4] = [
            &|c| reach - (c[2] - c[3]),
            &|c| reach + (c[2] - c[3]),
            &|c| c[banded] - (band[0] - slack),
            &|c| (band[1] + slack) - c[banded],
        ];
        for constraint in constraints {
            poly = clip(&poly, constraint);
            if poly.is_empty() {
                return false;
            }
        }
        true
    })
}

/// Height of the plane of `t` at `(x, z)`; `t` must not be edge-on.
fn plane_height(t: &[Vec3; 3], x: f32, z: f32) -> f32 {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    t[0].y - (n.x * (x - t[0].x) + n.z * (z - t[0].z)) / n.y
}

/// Clips the convex polygon `poly` to where the linear function `f` is not negative.
/// Empty if nothing is left.
fn clip(poly: &[Corner], f: &dyn Fn(&Corner) -> f32) -> Vec<Corner> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (j, u) in poly.iter().enumerate() {
        let v = &poly[(j + 1) % poly.len()];
        let (fu, fv) = (f(u), f(v));
        if fu >= 0.0 {
            out.push(*u);
        }
        if (fu > 0.0 && fv < 0.0) || (fu < 0.0 && fv > 0.0) {
            let t = fu / (fu - fv);
            out.push(std::array::from_fn(|k| u[k] + (v[k] - u[k]) * t));
        }
    }
    out
}

/// The polygon `a` ∩ `b` in the x-z plane (Sutherland-Hodgman clip of `a` by the edges of
/// `b`), with the plane heights of both triangles at each corner. Empty if they do not overlap.
fn plan_overlap(a: &[Vec3; 3], b: &[Vec3; 3]) -> Vec<Corner> {
    let mut poly: Vec<Corner> = a
        .iter()
        .map(|v| [v.x, v.z, v.y, plane_height(b, v.x, v.z)])
        .collect();
    let orientation =
        ((b[1].x - b[0].x) * (b[2].z - b[0].z) - (b[1].z - b[0].z) * (b[2].x - b[0].x)).signum();
    for i in 0..3 {
        let (p, q) = (b[i], b[(i + 1) % 3]);
        let side =
            |c: &Corner| orientation * ((q.x - p.x) * (c[1] - p.z) - (q.z - p.z) * (c[0] - p.x));
        poly = clip(&poly, &side);
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

/// Area of a simple polygon given by its corners, 0 for fewer than three. Computed in f64
/// relative to the first corner, so the distance from the origin does not cost precision.
fn polygon_area(poly: &[[f32; 2]]) -> f64 {
    let Some(first) = poly.first() else {
        return 0.0;
    };
    let local = |p: [f32; 2]| [0, 1].map(|i| f64::from(p[i]) - f64::from(first[i]));
    let doubled: f64 = (0..poly.len())
        .map(|j| {
            let (u, v) = (local(poly[j]), local(poly[(j + 1) % poly.len()]));
            u[0] * v[1] - u[1] * v[0]
        })
        .sum();
    doubled.abs() / 2.0
}

/// Mean width of a convex polygon: its area divided by its largest corner distance. 0 for a
/// polygon without extent.
fn polygon_width(poly: &[[f32; 2]]) -> f64 {
    let longest = poly
        .iter()
        .flat_map(|u| poly.iter().map(move |v| (u, v)))
        .map(|(u, v)| (f64::from(u[0]) - f64::from(v[0])).hypot(f64::from(u[1]) - f64::from(v[1])))
        .fold(0.0, f64::max);
    if longest > 0.0 {
        polygon_area(poly) / longest
    } else {
        0.0
    }
}
