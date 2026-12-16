//! Bounds of imported models with turned nodes (issue #142, AC1): `ImportedModel::bounds`
//! is the box around the transformed vertices, not around the transformed corners of each
//! mesh's box.
//!
//! Expected values by hand. Turning by θ about Y maps `(x, z)` to
//! `(x·cos θ + z·sin θ, −x·sin θ + z·cos θ)`.

#[path = "common/gltf_writer.rs"]
mod gltf_writer;

use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

use gltf_writer::{Prim, write_gltf};
use serde_json::{Value, json};
use vektoris_assets::gltf_import::import_gltf;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Vec3};

const EPS: f32 = 1e-4;

/// Bounds of the model with one mesh made of `prim` and the given nodes (node 0 is the root).
fn imported_bounds(prim: Prim, nodes: &Value) -> Aabb {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_gltf(dir.path(), &[vec![prim]], nodes, &[0]);
    match import_gltf(&path) {
        Ok(model) => model.bounds().expect("the model has a mesh"),
        Err(e) => panic!("import failed: {e}"),
    }
}

fn assert_bounds(actual: Aabb, min: [f32; 3], max: [f32; 3], what: &str) {
    let (min, max) = (Vec3::from_array(min), Vec3::from_array(max));
    assert!(
        (actual.min - min).abs().max_element() <= EPS
            && (actual.max - max).abs().max_element() <= EPS,
        "{what}: expected {min:?}..{max:?}, got {actual:?}"
    );
}

/// A box `x ∈ [-1, 1]`, `y ∈ [0, 1]`, `z ∈ [-2, 2]`; vertex `i` takes the maximum of x, y, z
/// for bits 0, 1, 2 of `i`.
fn box_prim() -> Prim {
    let positions = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { 0.0 } else { 1.0 },
                if i & 4 == 0 { -2.0 } else { 2.0 },
            ]
        })
        .collect();
    let quads: [[u32; 4]; 6] = [
        [0, 4, 6, 2],
        [5, 1, 3, 7],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    Prim {
        positions,
        triangles: quads
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect(),
        color: [0.5; 3],
        ..Prim::default()
    }
}

/// A sphere of radius 1 at the origin: 5 rings (latitudes −90°..90° in steps of 45°) of 8
/// vertices at longitudes `k · 45°`, so turning it by 45° about Y maps it onto itself.
fn sphere_prim() -> Prim {
    let vertex = |ring: u32, segment: u32| {
        let lat = (ring as f32 * 45.0 - 90.0).to_radians();
        let lon = (segment as f32 * 45.0).to_radians();
        [lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin()]
    };
    let positions = (0..5)
        .flat_map(|r| (0..8).map(move |s| vertex(r, s)))
        .collect();
    let mut triangles = Vec::new();
    for r in 0..4 {
        for s in 0..8 {
            let next = (s + 1) % 8;
            let (a, b, c, d) = (r * 8 + s, r * 8 + next, (r + 1) * 8 + next, (r + 1) * 8 + s);
            // The quads at the poles degenerate to one triangle.
            if r > 0 {
                triangles.push([a, c, b]);
            }
            if r < 3 {
                triangles.push([a, d, c]);
            }
        }
    }
    Prim {
        positions,
        triangles,
        color: [0.5; 3],
        ..Prim::default()
    }
}

/// Quaternion `[x, y, z, w]` of a turn by `deg` about +Y.
fn yaw(deg: f32) -> [f32; 4] {
    let half = deg.to_radians() / 2.0;
    [0.0, half.sin(), 0.0, half.cos()]
}

// AC1: a box and a sphere on a node turned by 45° about Y and moved by (3, 0, 0).
// Box: the half extents 1 and 2 both become (1 + 2)/√2 = 2.1213.
// Sphere: the turn maps its vertices onto themselves, so its bounds stay ±1 (the corners of
// its box would give ±√2).
#[test]
fn bounds_of_turned_meshes_are_the_vertex_bounds() {
    let nodes = json!([{ "mesh": 0, "rotation": yaw(45.0), "translation": [3.0, 0.0, 0.0] }]);
    let h = 3.0 * FRAC_1_SQRT_2;
    let b = imported_bounds(box_prim(), &nodes);
    assert_bounds(b, [3.0 - h, 0.0, -h], [3.0 + h, 1.0, h], "box");

    let b = imported_bounds(sphere_prim(), &nodes);
    assert_bounds(b, [2.0, -1.0, -1.0], [4.0, 1.0, 1.0], "sphere");
    let unit = Aabb {
        min: Vec3::NEG_ONE,
        max: Vec3::ONE,
    };
    let corners = unit.transformed(&Mat4::from_rotation_y(45_f32.to_radians()));
    assert!(
        b.size().x < corners.size().x - 0.8 && (corners.size().x - 2.0 * SQRT_2).abs() <= EPS,
        "sphere {b:?} should be smaller than the corner bounds {corners:?}"
    );
}

// AC1: the turn is split over two nodes (30° + 15°) with a scale of 2 and a translation on
// the parent: the sphere's bounds are ±2 around (0, 5, 1).
#[test]
fn bounds_use_the_whole_node_chain() {
    let nodes = json!([
        { "children": [1], "rotation": yaw(30.0), "scale": [2.0, 2.0, 2.0],
          "translation": [0.0, 5.0, 1.0] },
        { "mesh": 0, "rotation": yaw(15.0) }
    ]);
    let b = imported_bounds(sphere_prim(), &nodes);
    assert_bounds(b, [-2.0, 3.0, -1.0], [2.0, 7.0, 3.0], "nested sphere");
}
