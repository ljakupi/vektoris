//! Tests for `Mesh` (issue #3, criteria 3 to 6).

use super::{Mesh, MeshError};
use crate::color::LinearRgb;
use crate::geometry::Aabb;
use glam::Vec3;

const GREY: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.25,
    b: 0.125,
};

fn assert_vec_near(actual: Vec3, expected: Vec3, eps: f32) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "expected {expected:?}, got {actual:?} (eps {eps})"
    );
}

fn triangle_positions() -> Vec<Vec3> {
    // Counter-clockwise seen from +Z.
    vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    ]
}

/// Unit cube centred at the origin from 8 shared vertices. Vertex `i` has coordinates
/// `bit - 0.5` for bits x = i & 1, y = (i >> 1) & 1, z = (i >> 2) & 1.
fn cube_positions() -> Vec<Vec3> {
    (0..8u32)
        .map(|i| {
            Vec3::new(
                (i & 1) as f32 - 0.5,
                ((i >> 1) & 1) as f32 - 0.5,
                ((i >> 2) & 1) as f32 - 0.5,
            )
        })
        .collect()
}

/// 12 triangles, counter-clockwise seen from outside (hand-checked with cross products).
fn cube_indices() -> Vec<u32> {
    // Quads listed counter-clockwise from outside; split as (a, b, c), (a, c, d).
    let quads: [[u32; 4]; 6] = [
        [0, 4, 6, 2], // -X
        [5, 1, 3, 7], // +X
        [0, 1, 5, 4], // -Y
        [2, 6, 7, 3], // +Y
        [0, 2, 3, 1], // -Z
        [4, 5, 7, 6], // +Z
    ];
    quads
        .iter()
        .flat_map(|[a, b, c, d]| [*a, *b, *c, *a, *c, *d])
        .collect()
}

fn cube() -> Mesh {
    assert_cube_fixture_wound_outward();
    Mesh::new(cube_positions(), cube_indices(), GREY).expect("valid cube")
}

fn face_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    (b - a).cross(c - a).normalize()
}

/// Fixture precondition: every cube triangle faces away from the centre (no code under
/// test involved); called by the cube tests.
fn assert_cube_fixture_wound_outward() {
    let p = cube_positions();
    for tri in cube_indices().chunks(3) {
        let (a, b, c) = (p[tri[0] as usize], p[tri[1] as usize], p[tri[2] as usize]);
        let centroid = (a + b + c) / 3.0;
        assert!(face_normal(a, b, c).dot(centroid) > 0.0, "triangle {tri:?}");
    }
}

// AC3: no vertices or no indices -> Empty.
#[test]
fn new_rejects_empty() {
    assert_eq!(
        Mesh::new(Vec::new(), vec![0, 1, 2], GREY),
        Err(MeshError::Empty)
    );
    assert_eq!(
        Mesh::new(triangle_positions(), Vec::new(), GREY),
        Err(MeshError::Empty)
    );
    assert_eq!(
        Mesh::new(Vec::new(), Vec::new(), GREY),
        Err(MeshError::Empty)
    );
}

// AC3: 4 indices -> IndexCountNotMultipleOfThree.
#[test]
fn new_rejects_index_count_not_multiple_of_three() {
    assert_eq!(
        Mesh::new(triangle_positions(), vec![0, 1, 2, 0], GREY),
        Err(MeshError::IndexCountNotMultipleOfThree { count: 4 })
    );
}

// AC3: an index >= vertex count -> IndexOutOfRange.
#[test]
fn new_rejects_index_out_of_range() {
    assert_eq!(
        Mesh::new(triangle_positions(), vec![0, 1, 3], GREY),
        Err(MeshError::IndexOutOfRange {
            index: 3,
            vertex_count: 3
        })
    );
    assert_eq!(
        Mesh::new(triangle_positions(), vec![0, 1, 2, 2, 1, 99], GREY),
        Err(MeshError::IndexOutOfRange {
            index: 99,
            vertex_count: 3
        })
    );
}

// AC3: NaN or infinite positions -> NonFinite.
#[test]
fn new_rejects_non_finite_positions() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut p = triangle_positions();
        p[1].y = bad;
        assert_eq!(
            Mesh::new(p, vec![0, 1, 2], GREY),
            Err(MeshError::NonFinite),
            "position component {bad}"
        );
    }
}

// AC3: with_normals rejects a normal count mismatch.
#[test]
fn with_normals_rejects_count_mismatch() {
    assert_eq!(
        Mesh::with_normals(triangle_positions(), vec![Vec3::Z; 2], vec![0, 1, 2], GREY),
        Err(MeshError::NormalCountMismatch {
            normals: 2,
            positions: 3
        })
    );
}

// AC3: with_normals rejects zero-length normals. The issue names no dedicated variant,
// so only rejection is required here.
#[test]
fn with_normals_rejects_zero_length_normals() {
    let normals = vec![Vec3::Z, Vec3::ZERO, Vec3::Z];
    let result = Mesh::with_normals(triangle_positions(), normals, vec![0, 1, 2], GREY);
    assert!(result.is_err(), "zero-length normal accepted: {result:?}");
}

// AC3 (interface sketch): with_normals rejects non-finite normals and normalises valid ones.
#[test]
fn with_normals_rejects_non_finite_and_normalises() {
    let normals = vec![Vec3::Z, Vec3::new(0.0, f32::NAN, 1.0), Vec3::Z];
    assert!(Mesh::with_normals(triangle_positions(), normals, vec![0, 1, 2], GREY).is_err());

    let normals = vec![
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(3.0, 4.0, 0.0),
        Vec3::new(0.0, -0.5, 0.0),
    ];
    let m = Mesh::with_normals(triangle_positions(), normals, vec![0, 1, 2], GREY)
        .expect("valid normals");
    assert_vec_near(m.normals()[0], Vec3::Z, 1e-6);
    assert_vec_near(m.normals()[1], Vec3::new(0.6, 0.8, 0.0), 1e-6);
    assert_vec_near(m.normals()[2], Vec3::NEG_Y, 1e-6);
    assert_eq!(m.positions(), triangle_positions().as_slice());
    assert_eq!(m.indices(), &[0, 1, 2]);
    assert_eq!(m.base_color(), GREY);
}

// AC4: a counter-clockwise triangle in the XY plane (seen from +Z) gets +Z normals.
#[test]
fn triangle_normals_point_plus_z() {
    let m = Mesh::new(triangle_positions(), vec![0, 1, 2], GREY).expect("valid triangle");
    assert_eq!(m.positions(), triangle_positions().as_slice());
    assert_eq!(m.indices(), &[0, 1, 2]);
    assert_eq!(m.base_color(), GREY);
    assert_eq!(m.triangle_count(), 1);
    assert_eq!(m.normals().len(), 3);
    for n in m.normals() {
        assert_vec_near(*n, Vec3::Z, 1e-6);
    }
}

// AC4: every smooth normal of the shared-vertex cube is unit length and points away
// from the centre (each component has the sign of the corner's offset).
#[test]
fn cube_smooth_normals_point_outward() {
    let m = cube();
    assert_eq!(m.triangle_count(), 12);
    assert_eq!(m.normals().len(), 8);
    for (p, n) in m.positions().iter().zip(m.normals()) {
        assert!((n.length() - 1.0).abs() <= 1e-5, "normal {n:?} not unit");
        assert!(n.dot(*p) > 0.0, "normal {n:?} at {p:?} points inward");
        for axis in 0..3 {
            assert!(
                n[axis] * p[axis] > 0.0,
                "normal {n:?} at corner {p:?}: axis {axis} has the wrong sign"
            );
        }
    }
}

// AC5: flat shading of the cube gives 36 vertices, 12 triangles, face normals.
#[test]
fn cube_to_flat_shaded() {
    let m = cube();
    let flat = m.to_flat_shaded();
    assert_eq!(flat.positions().len(), 36);
    assert_eq!(flat.normals().len(), 36);
    assert_eq!(flat.indices().len(), 36);
    assert_eq!(flat.triangle_count(), 12);
    assert_eq!(flat.base_color(), GREY);
    // One vertex per corner: no vertex is shared between triangles.
    let mut seen = flat.indices().to_vec();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 36, "flat-shaded vertices are shared");

    let src_p = m.positions();
    let src_tris: Vec<[Vec3; 3]> = m
        .indices()
        .chunks(3)
        .map(|t| {
            [
                src_p[t[0] as usize],
                src_p[t[1] as usize],
                src_p[t[2] as usize],
            ]
        })
        .collect();
    let (p, n) = (flat.positions(), flat.normals());
    for (t, tri) in flat.indices().chunks(3).enumerate() {
        let corners = [p[tri[0] as usize], p[tri[1] as usize], p[tri[2] as usize]];
        // Same triangles, same order, same winding as the source mesh.
        assert_eq!(corners, src_tris[t], "triangle {t}");
        let face = face_normal(corners[0], corners[1], corners[2]);
        // Face normals of the cube are axis-aligned unit vectors pointing outward.
        let axis_aligned = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ]
        .iter()
        .any(|a| (face - *a).abs().max_element() <= 1e-6);
        assert!(axis_aligned, "face normal {face:?} of triangle {t}");
        for &i in tri {
            assert_vec_near(n[i as usize], face, 1e-6);
        }
    }
    assert_eq!(flat.bounds(), m.bounds());
}

// AC6: Mesh::bounds equals Aabb::from_points(positions).
#[test]
fn bounds_match_from_points() {
    let positions = vec![
        Vec3::new(1.0, 0.0, -2.0),
        Vec3::new(4.0, 0.5, 1.0),
        Vec3::new(2.0, 3.0, 0.0),
        Vec3::new(-1.0, 1.0, 5.0),
    ];
    let m = Mesh::new(positions.clone(), vec![0, 1, 2, 0, 2, 3], GREY).expect("valid mesh");
    let expected = Aabb {
        min: Vec3::new(-1.0, 0.0, -2.0),
        max: Vec3::new(4.0, 3.0, 5.0),
    };
    assert_eq!(m.bounds(), expected);
    assert_eq!(Some(m.bounds()), Aabb::from_points(positions));
    assert_eq!(
        cube().bounds(),
        Aabb {
            min: Vec3::splat(-0.5),
            max: Vec3::splat(0.5),
        }
    );
}
