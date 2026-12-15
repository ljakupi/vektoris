//! Primitive meshes (box, plane, cylinder, sphere, capsule, wedge, stairs) that follow the
//! asset placement rules: ground point at the origin, facing +Z, sized in metres.

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{DVec3, Vec3};
use vektoris_core::mesh::{Mesh, MeshError};

/// The kind of a generated primitive mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    /// An axis-aligned box of `size_m` (flat shaded).
    Box,
    /// A horizontal plane at `y = 0`, `x` by `z`; `size_m[1]` must be 0.
    Plane,
    /// A vertical cylinder: diameters `x`/`z` (elliptical if different), height `y`.
    Cylinder,
    /// An ellipsoid with diameters `x`/`y`/`z`.
    Sphere,
    /// A vertical capsule: diameter `x` (= `z`), total height `y` ≥ diameter.
    Capsule,
    /// A wedge (ramp): full height at −Z, zero height at +Z (flat shaded).
    Wedge,
    /// Stairs rising toward −Z with `max(1, round(height / 0.18))` steps (flat shaded).
    Stairs,
}

/// Number of segments around the vertical axis of curved primitives.
const SEGMENTS: usize = 32;
/// Number of latitude rings from pole to pole of a sphere (an equator ring is included).
const RINGS: usize = 16;
/// Height of one stair step in metres.
const STEP_HEIGHT_M: f32 = 0.18;
/// Upper bound on the number of stair steps (guards against absurd heights).
const MAX_STEPS: usize = 10_000;

/// Builds the mesh of a primitive with its ground point at the origin, facing +Z.
///
/// `size_m` is the bounding box: `x` by `y` by `z` in metres. Curved shapes use a fixed
/// tessellation (32 segments around, 16 rings pole to pole), so the output depends only
/// on the arguments. Boxes, wedges and stairs are flat shaded; the plane, cylinder
/// sides, spheres and capsules are smooth shaded. A cylinder's caps are flat.
///
/// A capsule with `size_m.x != size_m.z` has elliptical cross-sections and caps of height
/// `max(x, z) / 2`; `y` must be at least `max(x, z)`. When `y` equals that diameter the
/// capsule has no straight part and the mesh has one ring fewer than a taller capsule.
///
/// # Errors
/// Returns [`PrimitiveError::InvalidSize`] if `size_m` is not valid for `kind`: a
/// component is not finite or not positive, a plane's `y` is not exactly 0, a capsule is
/// shorter than its diameter, or stairs would need more than 10,000 steps (a height above about 1800 m).
pub fn primitive_mesh(
    kind: Primitive,
    size_m: Vec3,
    color: LinearRgb,
) -> Result<Mesh, PrimitiveError> {
    let invalid = |reason: &'static str| PrimitiveError::InvalidSize {
        kind,
        size_m: size_m.to_array(),
        reason,
    };
    let positive = |v: f32| v.is_finite() && v > 0.0;
    if kind == Primitive::Plane {
        if !positive(size_m.x) || !positive(size_m.z) {
            return Err(invalid("plane x and z must be finite and greater than 0"));
        }
        if size_m.y.is_nan() || size_m.y != 0.0 {
            return Err(invalid("plane size y must be exactly 0"));
        }
    } else if !positive(size_m.x) || !positive(size_m.y) || !positive(size_m.z) {
        return Err(invalid(
            "every size component must be finite and greater than 0",
        ));
    }
    if kind == Primitive::Capsule && size_m.y < size_m.x.max(size_m.z) {
        return Err(invalid("capsule height y must be at least its diameter"));
    }
    let steps = if kind == Primitive::Stairs {
        let steps = stair_steps(size_m.y);
        if steps > MAX_STEPS {
            return Err(invalid(
                "stairs would need more than 10000 steps (height above about 1800 m)",
            ));
        }
        steps
    } else {
        0
    };

    let (hx, hz) = (size_m.x / 2.0, size_m.z / 2.0);
    let height = size_m.y;
    let mesh = match kind {
        Primitive::Box => {
            let profile = [(-hz, 0.0), (hz, 0.0), (hz, height), (-hz, height)];
            flat_prism(&profile, hx, color)
        }
        Primitive::Wedge => {
            let profile = [(-hz, 0.0), (hz, 0.0), (-hz, height)];
            flat_prism(&profile, hx, color)
        }
        Primitive::Stairs => flat_prism(&stairs_profile(hz, height, steps), hx, color),
        Primitive::Plane => {
            let positions = vec![
                Vec3::new(-hx, 0.0, hz),
                Vec3::new(hx, 0.0, hz),
                Vec3::new(hx, 0.0, -hz),
                Vec3::new(-hx, 0.0, -hz),
            ];
            Mesh::new(positions, vec![0, 1, 2, 0, 2, 3], color)
        }
        Primitive::Cylinder => cylinder(hx, hz, height, color),
        Primitive::Sphere => lathe(hx, hz, height / 2.0, 0.0, color),
        Primitive::Capsule => {
            let cap = hx.max(hz);
            lathe(hx, hz, cap, height - 2.0 * cap, color)
        }
    };
    Ok(mesh.expect("primitive meshes are valid for validated sizes"))
}

/// Number of stair steps for a total height: `max(1, round(height / 0.18))`.
fn stair_steps(height_m: f32) -> usize {
    ((height_m / STEP_HEIGHT_M).round() as usize).max(1)
}

/// Triangle soup under construction.
#[derive(Default)]
struct Soup {
    positions: Vec<Vec3>,
    indices: Vec<u32>,
}

impl Soup {
    fn vertex(&mut self, p: Vec3) -> u32 {
        self.positions.push(p);
        (self.positions.len() - 1) as u32
    }

    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let (a, b, c) = (self.vertex(a), self.vertex(b), self.vertex(c));
        self.indices.extend([a, b, c]);
    }

    /// A quad `a b c d`, counter-clockwise seen from its front.
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
}

/// Stairs profile in `(z, y)`, counter-clockwise: the ground edge, then the treads from
/// +Z up to the top step at -Z, then back down the -Z face.
fn stairs_profile(hz: f32, height: f32, steps: usize) -> Vec<(f32, f32)> {
    let depth = 2.0 * hz / steps as f32;
    let z_at = |k: usize| {
        if k == steps {
            -hz
        } else {
            hz - k as f32 * depth
        }
    };
    let y_at = |k: usize| {
        if k == steps {
            height
        } else {
            height * k as f32 / steps as f32
        }
    };
    let mut profile = vec![(-hz, 0.0), (hz, 0.0)];
    for k in 1..=steps {
        profile.push((z_at(k - 1), y_at(k)));
        profile.push((z_at(k), y_at(k)));
    }
    profile
}

/// Extrudes a counter-clockwise `(z, y)` profile, star-shaped from its first vertex, over
/// `x in [-hx, hx]` and flat shades the result.
fn flat_prism(profile: &[(f32, f32)], hx: f32, color: LinearRgb) -> Result<Mesh, MeshError> {
    let at = |x: f32, (z, y): (f32, f32)| Vec3::new(x, y, z);
    let mut soup = Soup::default();
    for i in 1..profile.len() - 1 {
        let (p0, p1, p2) = (profile[0], profile[i], profile[i + 1]);
        soup.tri(at(-hx, p0), at(-hx, p1), at(-hx, p2));
        soup.tri(at(hx, p0), at(hx, p2), at(hx, p1));
    }
    for (i, &p) in profile.iter().enumerate() {
        let q = profile[(i + 1) % profile.len()];
        soup.quad(at(-hx, p), at(hx, p), at(hx, q), at(-hx, q));
    }
    // The soup has one vertex per corner, so per-vertex normals are face normals. They are
    // computed in f64 so extreme (tiny or huge) sizes cannot overflow or underflow.
    let mut normals = Vec::with_capacity(soup.positions.len());
    for tri in soup.positions.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|p| p.as_dvec3());
        let n = (b - a).cross(c - a);
        let n = if n.length_squared() > 0.0 && n.is_finite() {
            n.normalize().as_vec3()
        } else {
            Vec3::Y
        };
        normals.extend([n; 3]);
    }
    Mesh::with_normals(soup.positions, normals, soup.indices, color)
}

/// Unit normal of an ellipsoid with semi-axes `radii` at the unit-sphere direction `dir`:
/// proportional to `dir / radii`. Computed in f64 and scaled by the largest radius so any
/// finite positive radii give a finite unit vector.
fn ellipsoid_normal(dx: f32, dy: f32, dz: f32, radii: [f32; 3]) -> Vec3 {
    let r = radii.map(f64::from);
    let m = r[0].max(r[1]).max(r[2]);
    let n = DVec3::new(
        f64::from(dx) * (m / r[0]),
        f64::from(dy) * (m / r[1]),
        f64::from(dz) * (m / r[2]),
    );
    if n.length_squared() > 0.0 && n.is_finite() {
        n.normalize().as_vec3()
    } else {
        Vec3::Y
    }
}

/// Unit-circle direction of segment `i`: counter-clockwise seen from above, starting at +X.
fn ring_dir(i: usize) -> (f32, f32) {
    let (sin, cos) = (std::f32::consts::TAU * i as f32 / SEGMENTS as f32).sin_cos();
    (cos, -sin)
}

/// Vertical cylinder with smooth sides and flat caps.
fn cylinder(rx: f32, rz: f32, height: f32, color: LinearRgb) -> Result<Mesh, MeshError> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let n = SEGMENTS as u32;
    // Side: bottom ring at 0..n, top ring at n..2n.
    for y in [0.0, height] {
        for i in 0..SEGMENTS {
            let (c, s) = ring_dir(i);
            positions.push(Vec3::new(rx * c, y, rz * s));
            normals.push(ellipsoid_normal(c, 0.0, s, [rx, 1.0, rz]));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        indices.extend([i, j, n + j, i, n + j, n + i]);
    }
    // Caps: a centre vertex and a ring each.
    for (y, up) in [(0.0, false), (height, true)] {
        let normal = if up { Vec3::Y } else { Vec3::NEG_Y };
        let center = positions.len() as u32;
        positions.push(Vec3::new(0.0, y, 0.0));
        normals.push(normal);
        for i in 0..SEGMENTS {
            let (c, s) = ring_dir(i);
            positions.push(Vec3::new(rx * c, y, rz * s));
            normals.push(normal);
        }
        for i in 0..n {
            let a = center + 1 + i;
            let b = center + 1 + (i + 1) % n;
            if up {
                indices.extend([center, a, b]);
            } else {
                indices.extend([center, b, a]);
            }
        }
    }
    Mesh::with_normals(positions, normals, indices, color)
}

/// Smooth ellipsoid (`body == 0`) or capsule: caps of radii `(rx, cap, rz)` joined by a
/// straight part of height `body`, with single pole vertices and analytic normals.
fn lathe(rx: f32, rz: f32, cap: f32, body: f32, color: LinearRgb) -> Result<Mesh, MeshError> {
    let half = RINGS / 2;
    let total = 2.0 * cap + body;
    // (y, latitude) per ring, bottom to top; the equator ring is shared when body == 0.
    let latitude = |j: usize| (j as f32 - half as f32) * std::f32::consts::PI / RINGS as f32;
    let mut rings: Vec<(f32, f32)> = Vec::new();
    for j in 1..=half {
        let phi = latitude(j);
        rings.push((cap + cap * phi.sin(), phi));
    }
    let first_upper = if body > 0.0 { half } else { half + 1 };
    for j in first_upper..RINGS {
        let phi = latitude(j);
        rings.push((cap + body + cap * phi.sin(), phi));
    }

    let n = SEGMENTS as u32;
    let mut positions = vec![Vec3::ZERO];
    let mut normals = vec![Vec3::NEG_Y];
    for &(y, phi) in &rings {
        let (sin_phi, cos_phi) = phi.sin_cos();
        for i in 0..SEGMENTS {
            let (c, s) = ring_dir(i);
            positions.push(Vec3::new(rx * cos_phi * c, y, rz * cos_phi * s));
            normals.push(ellipsoid_normal(
                cos_phi * c,
                sin_phi,
                cos_phi * s,
                [rx, cap, rz],
            ));
        }
    }
    let top = positions.len() as u32;
    positions.push(Vec3::new(0.0, total, 0.0));
    normals.push(Vec3::Y);

    let ring_start = |r: usize| 1 + r as u32 * n;
    let mut indices: Vec<u32> = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        indices.extend([0, ring_start(0) + j, ring_start(0) + i]);
    }
    for r in 0..rings.len() - 1 {
        let (lo, hi) = (ring_start(r), ring_start(r + 1));
        for i in 0..n {
            let j = (i + 1) % n;
            indices.extend([lo + i, lo + j, hi + j, lo + i, hi + j, hi + i]);
        }
    }
    let last = ring_start(rings.len() - 1);
    for i in 0..n {
        let j = (i + 1) % n;
        indices.extend([top, last + i, last + j]);
    }
    Mesh::with_normals(positions, normals, indices, color)
}

/// Why a primitive could not be built.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PrimitiveError {
    /// `size_m` is not valid for this primitive kind.
    #[error("invalid size {size_m:?} for primitive {kind:?}: {reason}")]
    InvalidSize {
        /// The primitive kind.
        kind: Primitive,
        /// The rejected size in metres.
        size_m: [f32; 3],
        /// Why the size is invalid.
        reason: &'static str,
    },
}

#[cfg(test)]
mod tests;
