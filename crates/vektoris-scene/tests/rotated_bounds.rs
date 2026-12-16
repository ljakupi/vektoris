//! Bounds of turned objects (issue #142, AC1 and AC2): `Scene::bounds` and the `look_at`
//! target of an object use the transformed vertices, not the transformed corners of each
//! mesh's box.
//!
//! Expected values by hand. A yaw of θ about Y maps `(x, z)` to
//! `(x·cos θ + z·sin θ, −x·sin θ + z·cos θ)`.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

use vektoris_camera::{Camera, Lens};
use vektoris_core::Transform;
use vektoris_core::color::LinearRgb;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;
use vektoris_core::rotation;
use vektoris_scene::{NodeId, Scene, camera_from_spec};
use vektoris_schema::{CameraSpec, LookAt, load_json};

const EPS: f32 = 1e-4;
const GREY: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.5,
    b: 0.5,
};

fn empty_scene() -> Scene {
    let camera = Camera::look_at(Vec3::new(0.0, 1.0, 8.0), Vec3::ZERO, Lens::default());
    Scene::new(camera.expect("valid camera"))
}

/// Adds `mesh` as object `id`: a group node at `position` turned by `yaw_deg`, with the mesh
/// on the child `"{id}/mesh"`.
fn add_object(scene: &mut Scene, id: &str, mesh: Mesh, position: Vec3, yaw_deg: f32) -> NodeId {
    let mesh = scene.add_mesh(mesh);
    let placed = Transform::new(position, rotation::yaw_deg(yaw_deg), Vec3::ONE);
    let group = scene.add_node(id, None, placed, None).expect("group node");
    scene
        .add_node(
            format!("{id}/mesh"),
            Some(group),
            Transform::IDENTITY,
            Some(mesh),
        )
        .expect("mesh node");
    group
}

/// A box `x ∈ [-1, 1]`, `y ∈ [0, 1]`, `z ∈ [-2, 2]` (two triangles per side wall suffice).
fn box_mesh() -> Mesh {
    let ring = [(-1.0, -2.0), (1.0, -2.0), (1.0, 2.0), (-1.0, 2.0)];
    prism(&ring)
}

/// A wedge of height 1 over the right triangle (0, 0), (2, 0), (0, 2) in the x/z plane. Its
/// box has a fourth corner (2, 2) where the mesh has no vertex.
fn wedge_mesh() -> Mesh {
    prism(&[(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)])
}

/// The side walls of a prism `y ∈ [0, 1]` over the `(x, z)` points.
fn prism(ring: &[(f32, f32)]) -> Mesh {
    let n = u32::try_from(ring.len()).expect("small ring");
    let positions = [0.0, 1.0]
        .iter()
        .flat_map(|&y| ring.iter().map(move |&(x, z)| Vec3::new(x, y, z)))
        .collect();
    let indices = (0..n)
        .map(|i| (i, (i + 1) % n))
        .flat_map(|(a, b)| [a, a + n, b + n, a, b + n, b])
        .collect();
    Mesh::new(positions, indices, GREY).expect("valid prism")
}

/// A sphere of radius 1 at the origin with 8 vertices per ring at longitudes `k · 45°`: a
/// turn by 45° about Y maps it onto itself.
fn sphere_mesh() -> Mesh {
    let positions: Vec<Vec3> = (0..5u8)
        .flat_map(|ring| (0..8u8).map(move |segment| (ring, segment)))
        .map(|(ring, segment)| {
            let lat = (f32::from(ring) * 45.0 - 90.0).to_radians();
            let lon = (f32::from(segment) * 45.0).to_radians();
            Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin())
        })
        .collect();
    let indices = (0..4u32)
        .flat_map(|r| (0..8u32).map(move |s| (r * 8 + s, r * 8 + (s + 1) % 8)))
        .flat_map(|(a, b)| [a, b + 8, b, a, a + 8, b + 8])
        .collect();
    Mesh::new(positions, indices, GREY).expect("valid sphere")
}

fn assert_bounds(actual: Option<Aabb>, min: Vec3, max: Vec3, what: &str) {
    let b = actual.unwrap_or_else(|| panic!("{what}: no bounds"));
    assert!(
        (b.min - min).abs().max_element() <= EPS && (b.max - max).abs().max_element() <= EPS,
        "{what}: expected {min:?}..{max:?}, got {b:?}"
    );
}

// AC1: a box (half extents 1 and 2) turned by 45° reaches (1 + 2)/√2 on x and z; a sphere
// turned by 45° keeps its bounds (the corners of its box would give ±√2). Together: the
// union of both.
#[test]
fn scene_bounds_of_turned_objects_are_the_vertex_bounds() {
    let h = 3.0 * FRAC_1_SQRT_2;
    let mut scene = empty_scene();
    add_object(&mut scene, "box", box_mesh(), Vec3::X, 45.0);
    let (min, max) = (Vec3::new(1.0 - h, 0.0, -h), Vec3::new(1.0 + h, 1.0, h));
    assert_bounds(scene.bounds(), min, max, "box");

    let mut scene = empty_scene();
    let at = Vec3::new(-5.0, 1.0, 0.0);
    add_object(&mut scene, "ball", sphere_mesh(), at, 45.0);
    assert_bounds(scene.bounds(), at - Vec3::ONE, at + Vec3::ONE, "sphere");

    add_object(&mut scene, "box", box_mesh(), Vec3::X, 45.0);
    let (min, max) = (Vec3::new(-6.0, 0.0, -h), Vec3::new(1.0 + h, 2.0, h));
    assert_bounds(scene.bounds(), min, max, "sphere and box");
}

/// A camera spec at `position` looking at object `id`, with the schema's default lens.
fn spec_looking_at(id: &str, position: [f32; 3]) -> CameraSpec {
    let text = r#"{
        "shot": "rotated_bounds", "duration_s": 1.0, "fps": 24,
        "set": [{ "id": "box", "primitive": "box", "size_m": [1.0, 1.0, 1.0] }],
        "camera": { "position_m": [0.0, 1.0, 8.0], "look_at": [0.0, 0.0, 0.0] }
    }"#;
    let shot = load_json(text).expect("valid shot");
    CameraSpec {
        position_m: position,
        look_at: LookAt::Object(id.to_owned()),
        ..shot.shot().camera.clone()
    }
}

// AC2: the wedge turned by 45° has its floor points at (0, 0), (√2, −√2) and (√2, √2), so
// its bounds are x 0..√2, z −√2..√2 and the centre is (√2/2, 0.5, 0) from its position
// (1, 0, 2). The corners of its box would move the centre by √2/2 = 0.71 m along x. The
// other object does not count.
#[test]
fn look_at_targets_the_vertex_centre_of_a_turned_object() {
    let mut scene = empty_scene();
    let wedge = add_object(
        &mut scene,
        "wedge",
        wedge_mesh(),
        Vec3::new(1.0, 0.0, 2.0),
        45.0,
    );
    let other = add_object(
        &mut scene,
        "box",
        box_mesh(),
        Vec3::new(-4.0, 0.0, 0.0),
        0.0,
    );
    let objects = BTreeMap::from([("wedge".to_owned(), wedge), ("box".to_owned(), other)]);
    let centre = Vec3::new(1.0 + SQRT_2 / 2.0, 0.5, 2.0);
    for position in [[0.0, 1.6, 8.0], [6.0, 3.0, 2.0]] {
        let camera = camera_from_spec(&spec_looking_at("wedge", position), &objects, &scene)
            .expect("valid camera");
        let distance = (centre - camera.position).length();
        let reached = camera.position + camera.forward() * distance;
        assert!(
            (reached - centre).abs().max_element() <= EPS,
            "from {position:?}: looks at {reached:?}, expected {centre:?}"
        );
    }
}
