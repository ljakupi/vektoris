//! Tests for `primitive_mesh` (issue #19, criteria 1–6).
//!
//! Face normals are computed here from the triangle winding (counter-clockwise front
//! faces): `n = (b - a) × (c - a)`.

use std::collections::BTreeMap;

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

use super::{Primitive, PrimitiveError, primitive_mesh};

const COLOR: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.25,
    b: 0.125,
};

const ALL_KINDS: [Primitive; 7] = [
    Primitive::Box,
    Primitive::Plane,
    Primitive::Cylinder,
    Primitive::Sphere,
    Primitive::Capsule,
    Primitive::Wedge,
    Primitive::Stairs,
];

/// Closed shapes (criterion 3): everything except the plane. Stairs are closed but not
/// convex.
const CLOSED_KINDS: [Primitive; 6] = [
    Primitive::Box,
    Primitive::Cylinder,
    Primitive::Sphere,
    Primitive::Capsule,
    Primitive::Wedge,
    Primitive::Stairs,
];

/// Closed convex shapes (criterion 2).
const CONVEX_KINDS: [Primitive; 5] = [
    Primitive::Box,
    Primitive::Cylinder,
    Primitive::Sphere,
    Primitive::Capsule,
    Primitive::Wedge,
];

/// Several valid sizes per kind (x, y, z in metres).
fn sizes(kind: Primitive) -> Vec<Vec3> {
    match kind {
        Primitive::Plane => vec![
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(2.0, 0.0, 3.0),
            Vec3::new(10.0, 0.0, 0.5),
        ],
        // Diameter x = z, height y >= diameter.
        Primitive::Capsule => vec![
            Vec3::new(0.5, 1.8, 0.5),
            Vec3::new(1.0, 2.0, 1.0),
            Vec3::new(0.2, 3.0, 0.2),
        ],
        // Heights 0.9 m (5 steps), 0.1 m (1 step), 3.0 m (17 steps).
        Primitive::Stairs => vec![
            Vec3::new(1.0, 0.9, 2.0),
            Vec3::new(0.8, 0.1, 0.5),
            Vec3::new(1.2, 3.0, 4.0),
        ],
        _ => vec![
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(2.0, 0.5, 3.0),
            Vec3::new(0.3, 2.5, 0.7),
        ],
    }
}

fn build(kind: Primitive, size: Vec3) -> Mesh {
    match primitive_mesh(kind, size, COLOR) {
        Ok(mesh) => mesh,
        Err(e) => panic!("{kind:?} {size:?} should be valid, got {e}"),
    }
}

fn triangles(mesh: &Mesh) -> Vec<[usize; 3]> {
    mesh.indices()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
        .collect()
}

fn corners(mesh: &Mesh, tri: [usize; 3]) -> [Vec3; 3] {
    let p = mesh.positions();
    [p[tri[0]], p[tri[1]], p[tri[2]]]
}

/// Unnormalised face normal from the counter-clockwise winding.
fn face_cross(mesh: &Mesh, tri: [usize; 3]) -> Vec3 {
    let [a, b, c] = corners(mesh, tri);
    (b - a).cross(c - a)
}

/// Unit face normal; panics on a degenerate (zero-area) triangle, whose normal would be
/// undefined.
fn face_normal(kind: Primitive, size: Vec3, mesh: &Mesh, tri: [usize; 3]) -> Vec3 {
    let n = face_cross(mesh, tri);
    assert!(
        n.length() > 1e-9,
        "{kind:?} {size:?}: degenerate triangle {:?}",
        corners(mesh, tri)
    );
    n.normalize()
}

fn face_centroid(mesh: &Mesh, tri: [usize; 3]) -> Vec3 {
    let [a, b, c] = corners(mesh, tri);
    (a + b + c) / 3.0
}

/// Signed volume enclosed by the triangles (positive when faces point outward).
fn signed_volume(mesh: &Mesh) -> f32 {
    triangles(mesh)
        .into_iter()
        .map(|tri| {
            let [a, b, c] = corners(mesh, tri);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// Maps every vertex to the first earlier vertex within 1e-6 m (welding).
fn weld(mesh: &Mesh) -> Vec<usize> {
    let p = mesh.positions();
    let mut canonical: Vec<usize> = Vec::with_capacity(p.len());
    let mut reps: Vec<usize> = Vec::new();
    for (i, &pos) in p.iter().enumerate() {
        match reps.iter().find(|&&r| p[r].distance(pos) <= 1e-6) {
            Some(&r) => canonical.push(r),
            None => {
                reps.push(i);
                canonical.push(i);
            }
        }
    }
    canonical
}

fn assert_vec_close(actual: Vec3, expected: Vec3, tol: f32, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= tol,
        "{what}: got {actual:?}, expected {expected:?} (tolerance {tol})"
    );
}

// AC1: for every kind and several sizes, bounds size equals size_m (plane y = 0) and the
// ground point is the origin, both within 1e-5.
#[test]
fn bounds_match_size_and_ground_point_is_origin() {
    for kind in ALL_KINDS {
        for size in sizes(kind) {
            let mesh = build(kind, size);
            let bounds = mesh.bounds();
            assert_vec_close(
                bounds.size(),
                size,
                1e-5,
                &format!("{kind:?} {size:?} bounds size"),
            );
            assert_vec_close(
                bounds.ground_point(),
                Vec3::ZERO,
                1e-5,
                &format!("{kind:?} {size:?} ground point"),
            );
        }
    }
}

// AC1: the plane lies exactly in y = 0.
#[test]
fn plane_lies_in_ground() {
    for size in sizes(Primitive::Plane) {
        let mesh = build(Primitive::Plane, size);
        for p in mesh.positions() {
            assert!(
                p.y.abs() <= 1e-6,
                "plane {size:?}: vertex {p:?} not at y = 0"
            );
        }
    }
}

// AC1 (boundary): a capsule exactly as tall as its diameter is valid (height >= diameter)
// and still fits its size.
#[test]
fn capsule_with_height_equal_to_diameter_is_valid() {
    let size = Vec3::new(0.6, 0.6, 0.6);
    let mesh = build(Primitive::Capsule, size);
    assert_vec_close(mesh.bounds().size(), size, 1e-5, "capsule bounds");
    assert_vec_close(
        mesh.bounds().ground_point(),
        Vec3::ZERO,
        1e-5,
        "capsule ground",
    );
}

// AC1 / scope: the requested colour is carried by the mesh.
#[test]
fn base_color_is_kept() {
    for kind in ALL_KINDS {
        let mesh = build(kind, sizes(kind)[0]);
        assert_eq!(mesh.base_color(), COLOR, "{kind:?}");
    }
}

// AC2: every vertex normal is unit length, and no vertex normal points against the face
// it belongs to.
#[test]
fn normals_are_unit_and_agree_with_faces() {
    for kind in ALL_KINDS {
        for size in sizes(kind) {
            let mesh = build(kind, size);
            assert_eq!(mesh.normals().len(), mesh.positions().len());
            for n in mesh.normals() {
                assert!(
                    (n.length() - 1.0).abs() <= 1e-5,
                    "{kind:?} {size:?}: normal {n:?} is not unit length"
                );
            }
            for tri in triangles(&mesh) {
                let face = face_normal(kind, size, &mesh, tri);
                for &v in &tri {
                    let n = mesh.normals()[v];
                    assert!(
                        n.dot(face) > 0.0,
                        "{kind:?} {size:?}: vertex normal {n:?} opposes face normal {face:?}"
                    );
                }
            }
        }
    }
}

// AC2: for closed convex shapes every face normal (from the CCW winding) points away from
// the shape's centroid: dot(face normal, face centroid - shape centroid) > 0 for every
// triangle, including sphere/capsule poles and cylinder caps.
//
// Centroids by hand: box, cylinder, sphere and capsule are symmetric about their centre
// (0, y/2, 0). The wedge's cross-section is the right triangle (z, y) =
// (-z/2, 0), (-z/2, y), (z/2, 0), whose centroid is (-z/6, y/3); the bounds centre would
// lie on the slope, so it is not used.
#[test]
fn convex_face_normals_point_away_from_centroid() {
    for kind in CONVEX_KINDS {
        for size in sizes(kind) {
            let centroid = match kind {
                Primitive::Wedge => Vec3::new(0.0, size.y / 3.0, -size.z / 6.0),
                _ => Vec3::new(0.0, size.y / 2.0, 0.0),
            };
            let mesh = build(kind, size);
            for tri in triangles(&mesh) {
                let n = face_normal(kind, size, &mesh, tri);
                let d = n.dot(face_centroid(&mesh, tri) - centroid);
                assert!(
                    d > 1e-6,
                    "{kind:?} {size:?}: face {:?} with normal {n:?} does not point away \
                     from centroid {centroid:?} (dot {d})",
                    corners(&mesh, tri)
                );
            }
        }
    }
}

// AC2: the plane's front faces point up (+Y), towards a camera above the ground.
#[test]
fn plane_faces_point_up() {
    for size in sizes(Primitive::Plane) {
        let mesh = build(Primitive::Plane, size);
        for tri in triangles(&mesh) {
            let n = face_normal(Primitive::Plane, size, &mesh, tri);
            assert!(n.y > 0.9999, "plane {size:?}: face normal {n:?} is not +Y");
        }
        for n in mesh.normals() {
            assert!(
                n.y > 0.9999,
                "plane {size:?}: vertex normal {n:?} is not +Y"
            );
        }
    }
}

// AC2 / scope: boxes, wedges and stairs are flat shaded: every corner's normal equals its
// face normal.
#[test]
fn box_wedge_stairs_are_flat_shaded() {
    for kind in [Primitive::Box, Primitive::Wedge, Primitive::Stairs] {
        for size in sizes(kind) {
            let mesh = build(kind, size);
            for tri in triangles(&mesh) {
                let face = face_normal(kind, size, &mesh, tri);
                for &v in &tri {
                    let n = mesh.normals()[v];
                    assert!(
                        n.dot(face) > 0.9999,
                        "{kind:?} {size:?}: vertex normal {n:?} differs from face {face:?}"
                    );
                }
            }
        }
    }
}

// AC2 / scope: curved shapes are smooth shaded. For a round sphere the smooth normal at
// each vertex is the radial direction from the centre (0, r, 0); a flat-shaded sphere with
// 32 x 16 segments would be off by several degrees.
#[test]
fn round_sphere_is_smooth_shaded() {
    let size = Vec3::splat(2.0);
    let center = Vec3::new(0.0, 1.0, 0.0);
    let mesh = build(Primitive::Sphere, size);
    for (p, n) in mesh.positions().iter().zip(mesh.normals()) {
        let radial = (*p - center).normalize();
        assert!(
            n.dot(radial) > 0.999,
            "sphere vertex {p:?}: normal {n:?} is not radial {radial:?}"
        );
    }
}

// AC2 / AC3: closed shapes enclose a positive volume (outward CCW faces). Box and wedge
// volumes are exact: x*y*z and x*y*z/2 (triangular prism). Stairs lie inside their box.
#[test]
fn closed_shapes_enclose_positive_volume() {
    for kind in CLOSED_KINDS {
        for size in sizes(kind) {
            let mesh = build(kind, size);
            let v = signed_volume(&mesh);
            let box_v = size.x * size.y * size.z;
            assert!(
                v > 0.0,
                "{kind:?} {size:?}: signed volume {v} is not positive"
            );
            assert!(
                v <= box_v * (1.0 + 1e-4),
                "{kind:?} {size:?}: volume {v} exceeds bounding box {box_v}"
            );
            let expected = match kind {
                Primitive::Box => Some(box_v),
                Primitive::Wedge => Some(box_v / 2.0),
                _ => None,
            };
            if let Some(expected) = expected {
                assert!(
                    (v - expected).abs() <= 1e-4 * expected,
                    "{kind:?} {size:?}: volume {v}, expected {expected}"
                );
            }
        }
    }
}

// AC3: closed shapes are watertight: after welding positions within 1e-6, every
// undirected edge is shared by exactly two triangles.
#[test]
fn closed_shapes_are_watertight() {
    for kind in CLOSED_KINDS {
        for size in sizes(kind) {
            let mesh = build(kind, size);
            let canonical = weld(&mesh);
            let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for tri in triangles(&mesh) {
                let w = tri.map(|v| canonical[v]);
                for (a, b) in [(w[0], w[1]), (w[1], w[2]), (w[2], w[0])] {
                    assert_ne!(a, b, "{kind:?} {size:?}: triangle collapses after welding");
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            assert!(!edges.is_empty());
            for ((a, b), count) in edges {
                assert_eq!(
                    count,
                    2,
                    "{kind:?} {size:?}: edge {:?}-{:?} is shared by {count} triangles",
                    mesh.positions()[a],
                    mesh.positions()[b]
                );
            }
        }
    }
}

// AC4: the wedge has full height at -Z and zero height at +Z: every vertex at max y is at
// z = min z, and the +Z end has only vertices at y = 0.
#[test]
fn wedge_is_tall_at_negative_z() {
    for size in sizes(Primitive::Wedge) {
        let mesh = build(Primitive::Wedge, size);
        let b = mesh.bounds();
        let mut top_count = 0;
        for p in mesh.positions() {
            if (p.y - b.max.y).abs() <= 1e-5 {
                top_count += 1;
                assert!(
                    (p.z - b.min.z).abs() <= 1e-5,
                    "wedge {size:?}: top vertex {p:?} is not at min z {}",
                    b.min.z
                );
            }
            if (p.z - b.max.z).abs() <= 1e-5 {
                assert!(
                    p.y.abs() <= 1e-5,
                    "wedge {size:?}: vertex {p:?} at +Z end is above the ground"
                );
            }
        }
        assert!(top_count > 0);
        assert!((b.max.y - size.y).abs() <= 1e-5);
        assert!((b.min.z + size.z / 2.0).abs() <= 1e-5);
    }
}

/// Distinct heights (> 0) of up-facing faces, with the mean z of each level's faces.
fn tread_levels(size: Vec3, mesh: &Mesh) -> Vec<(f32, f32, f32)> {
    // (level y, mean z of tread face centroids, min z of tread vertices)
    let mut levels: Vec<(f32, Vec<f32>, f32)> = Vec::new();
    for tri in triangles(mesh) {
        let n = face_normal(Primitive::Stairs, size, mesh, tri);
        if n.y < 0.9999 {
            continue;
        }
        let c = face_centroid(mesh, tri);
        if c.y <= 1e-5 {
            continue;
        }
        let min_z = corners(mesh, tri)
            .iter()
            .map(|p| p.z)
            .fold(f32::INFINITY, f32::min);
        match levels.iter_mut().find(|l| (l.0 - c.y).abs() <= 1e-5) {
            Some(l) => {
                l.1.push(c.z);
                l.2 = l.2.min(min_z);
            }
            None => levels.push((c.y, vec![c.z], min_z)),
        }
    }
    let mut out: Vec<(f32, f32, f32)> = levels
        .into_iter()
        .map(|(y, zs, min_z)| (y, zs.iter().sum::<f32>() / zs.len() as f32, min_z))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

// AC4: step count = max(1, round(height / 0.18)), counted as the distinct heights of the
// up-facing treads. Hand computation: 0.05/0.18 = 0.28 -> 0 -> 1; 0.1/0.18 = 0.56 -> 1;
// 0.9/0.18 = 5; 1.0/0.18 = 5.56 -> 6; 3.0/0.18 = 16.67 -> 17. Equal risers: tread k is at
// k * height / count.
#[test]
fn stairs_step_count_follows_rule() {
    for (height, count) in [(0.05, 1), (0.1, 1), (0.9, 5), (1.0, 6), (3.0, 17)] {
        let size = Vec3::new(1.0, height, 2.0);
        let mesh = build(Primitive::Stairs, size);
        let levels = tread_levels(size, &mesh);
        assert_eq!(
            levels.len(),
            count,
            "stairs height {height}: tread levels {:?}",
            levels.iter().map(|l| l.0).collect::<Vec<_>>()
        );
        for (k, level) in levels.iter().enumerate() {
            let expected = (k + 1) as f32 * height / count as f32;
            assert!(
                (level.0 - expected).abs() <= 1e-5,
                "stairs height {height}: tread {} at y {}, expected {expected}",
                k + 1,
                level.0
            );
        }
    }
}

// AC4: stairs rise toward -Z: higher treads lie further toward -Z, and the top step is at
// the -Z end.
#[test]
fn stairs_top_step_is_at_negative_z() {
    for size in [
        Vec3::new(1.0, 0.9, 2.0),
        Vec3::new(1.2, 3.0, 4.0),
        Vec3::new(0.8, 1.0, 1.5),
    ] {
        let mesh = build(Primitive::Stairs, size);
        let b = mesh.bounds();
        let levels = tread_levels(size, &mesh);
        assert!(levels.len() > 1, "stairs {size:?}: expected several steps");
        for pair in levels.windows(2) {
            assert!(
                pair[1].1 < pair[0].1,
                "stairs {size:?}: tread at y {} (mean z {}) is not toward -Z of tread at y \
                 {} (mean z {})",
                pair[1].0,
                pair[1].1,
                pair[0].0,
                pair[0].1
            );
        }
        let top = levels[levels.len() - 1];
        assert!(
            (top.0 - size.y).abs() <= 1e-5,
            "stairs {size:?}: top tread y {}",
            top.0
        );
        assert!(
            (top.2 - b.min.z).abs() <= 1e-5,
            "stairs {size:?}: top tread min z {} is not the -Z end {}",
            top.2,
            b.min.z
        );
        assert!(
            top.1 < 0.0,
            "stairs {size:?}: top tread mean z {} not on -Z side",
            top.1
        );
    }
}

fn assert_invalid(kind: Primitive, size: Vec3) {
    match primitive_mesh(kind, size, COLOR) {
        Err(PrimitiveError::InvalidSize {
            kind: k,
            size_m,
            reason,
        }) => {
            assert_eq!(k, kind, "{kind:?} {size:?}: wrong kind in error");
            let expected = size.to_array();
            for i in 0..3 {
                assert_eq!(
                    size_m[i].to_bits(),
                    expected[i].to_bits(),
                    "{kind:?} {size:?}: wrong size in error"
                );
            }
            assert!(!reason.is_empty(), "{kind:?} {size:?}: empty reason");
        }
        Ok(_) => panic!("{kind:?} {size:?}: expected InvalidSize, got a mesh"),
    }
}

// AC5: sizes <= 0 or non-finite in any component are rejected for every kind (for the
// plane, only x and z; its y must be exactly 0).
#[test]
fn non_positive_and_non_finite_sizes_are_invalid() {
    let bad = [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for kind in ALL_KINDS {
        let base = sizes(kind)[0];
        for axis in 0..3 {
            if kind == Primitive::Plane && axis == 1 {
                continue;
            }
            for value in bad {
                let mut size = base;
                size[axis] = value;
                // Keep capsule x = z so only the bad value is wrong.
                if kind == Primitive::Capsule && axis != 1 {
                    size.x = value;
                    size.z = value;
                }
                assert_invalid(kind, size);
            }
        }
    }
}

// AC5: a plane with y != 0 is invalid (including non-finite y).
#[test]
fn plane_with_nonzero_height_is_invalid() {
    for y in [0.1, 1.0, -0.5, 1e-3, f32::NAN, f32::INFINITY] {
        assert_invalid(Primitive::Plane, Vec3::new(2.0, y, 3.0));
    }
}

// AC5: a capsule shorter than its diameter is invalid.
#[test]
fn capsule_shorter_than_diameter_is_invalid() {
    for size in [
        Vec3::new(1.0, 0.5, 1.0),
        Vec3::new(0.6, 0.59, 0.6),
        Vec3::new(2.0, 1.0, 2.0),
    ] {
        assert_invalid(Primitive::Capsule, size);
    }
}

// AC6: output is deterministic: two calls give identical meshes, bit for bit.
#[test]
fn output_is_deterministic() {
    for kind in ALL_KINDS {
        for size in sizes(kind) {
            let a = build(kind, size);
            let b = build(kind, size);
            assert_eq!(a, b, "{kind:?} {size:?}");
            assert_eq!(a.indices(), b.indices());
            let bits = |m: &Mesh| -> Vec<u32> {
                m.positions()
                    .iter()
                    .chain(m.normals())
                    .flat_map(|v| v.to_array())
                    .map(f32::to_bits)
                    .collect()
            };
            assert_eq!(bits(&a), bits(&b), "{kind:?} {size:?}: not bit-identical");
        }
    }
}

// AC6 / scope: fixed tessellation (32 segments around, 16 rings): the triangle count of a
// curved shape does not depend on its size.
#[test]
fn tessellation_is_independent_of_size() {
    for kind in [Primitive::Cylinder, Primitive::Sphere, Primitive::Capsule] {
        let counts: Vec<usize> = sizes(kind)
            .into_iter()
            .map(|s| build(kind, s).triangle_count())
            .collect();
        assert!(
            counts.iter().all(|&c| c == counts[0]),
            "{kind:?}: triangle counts {counts:?} vary with size"
        );
        assert!(
            counts[0] >= 2 * 32,
            "{kind:?}: only {} triangles",
            counts[0]
        );
    }
}
