//! Tests for `Scene` (issue #6, criteria 1 to 4, 6 and 7).

use super::{CUTAWAY_MIN_DOT, NodeRole};
use super::{DrawItem, MeshId, NodeId, Scene, SceneError};
use crate::generators::Wall;
use crate::lights::Lights;
use vektoris_camera::{Camera, Lens};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{Mat4, Quat, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::rotation::yaw_deg;
use vektoris_core::transform::Transform;

fn camera() -> Camera {
    Camera::look_at(Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO, Lens::default()).expect("valid look-at")
}

/// A unit cube centred at the origin (bounds ±0.5 on every axis).
fn unit_cube() -> Mesh {
    let positions = (0..8)
        .map(|i| {
            let c = |bit: u32| if i & bit == 0 { -0.5 } else { 0.5 };
            Vec3::new(c(1), c(2), c(4))
        })
        .collect();
    // Vertex index = x | y<<1 | z<<2. Two counter-clockwise triangles per face.
    let indices = vec![
        0, 2, 6, 0, 6, 4, // -x
        1, 5, 7, 1, 7, 3, // +x
        0, 4, 5, 0, 5, 1, // -y
        2, 3, 7, 2, 7, 6, // +y
        0, 1, 3, 0, 3, 2, // -z
        4, 6, 7, 4, 7, 5, // +z
    ];
    Mesh::new(
        positions,
        indices,
        LinearRgb {
            r: 0.5,
            g: 0.5,
            b: 0.5,
        },
    )
    .expect("valid cube")
}

fn assert_mat_close(got: Mat4, expected: Mat4, tol: f32) {
    let (g, e) = (got.to_cols_array(), expected.to_cols_array());
    for i in 0..16 {
        assert!(
            (g[i] - e[i]).abs() <= tol,
            "element {i}: got {}, expected {}\n got {got:?}\n expected {expected:?}",
            g[i],
            e[i]
        );
    }
}

fn assert_vec_close(got: Vec3, expected: Vec3, tol: f32) {
    assert!(
        (got - expected).abs().max_element() <= tol,
        "got {got:?}, expected {expected:?}"
    );
}

fn nodes_of(list: &[DrawItem]) -> Vec<NodeId> {
    list.iter().map(|d| d.node).collect()
}

// Interface sketch: `Scene::new` uses default lights and background #9aa4ad.
#[test]
fn new_scene_has_default_lights_and_background() {
    let cam = camera();
    let scene = Scene::new(cam);
    assert_eq!(scene.camera, cam);
    assert_eq!(scene.lights, Lights::default());
    assert_eq!(
        scene.background,
        Srgb8 {
            r: 0x9a,
            g: 0xa4,
            b: 0xad
        }
    );
}

// AC1: a node with an unknown parent is rejected with `UnknownParent`.
#[test]
fn add_node_with_unknown_parent_fails() {
    let mut scene = Scene::new(camera());
    let bogus = NodeId(7);
    assert_eq!(
        scene.add_node("child", Some(bogus), Transform::IDENTITY, None),
        Err(SceneError::UnknownParent { parent: bogus })
    );

    // A node that exists is accepted as parent; an ID never handed out is not.
    let root = scene
        .add_node("root", None, Transform::IDENTITY, None)
        .expect("root node");
    assert!(
        scene
            .add_node("child", Some(root), Transform::IDENTITY, None)
            .is_ok()
    );
    let next = NodeId(u32::MAX);
    assert_eq!(
        scene.add_node("orphan", Some(next), Transform::IDENTITY, None),
        Err(SceneError::UnknownParent { parent: next })
    );
}

// AC1: a node with an unknown mesh is rejected with `UnknownMesh`.
#[test]
fn add_node_with_unknown_mesh_fails() {
    let mut scene = Scene::new(camera());
    let bogus = MeshId(0);
    assert_eq!(
        scene.add_node("box", None, Transform::IDENTITY, Some(bogus)),
        Err(SceneError::UnknownMesh { mesh: bogus })
    );

    let cube = scene.add_mesh(unit_cube());
    assert!(
        scene
            .add_node("box", None, Transform::IDENTITY, Some(cube))
            .is_ok()
    );
    let next = MeshId(u32::MAX);
    assert_eq!(
        scene.add_node("box2", None, Transform::IDENTITY, Some(next)),
        Err(SceneError::UnknownMesh { mesh: next })
    );
}

// AC2: world matrix of a grandchild = parent · child · grandchild local matrices.
#[test]
fn grandchild_world_matrix_is_parent_chain_product() {
    let mut scene = Scene::new(camera());
    // Parent: translate (1, 0, 0), rotate +90° about Y.
    let p = Transform::new(
        Vec3::new(1.0, 0.0, 0.0),
        Quat::from_rotation_y(90_f32.to_radians()),
        Vec3::ONE,
    );
    // Child: translate (0, 0, 2), uniform scale 2.
    let c = Transform::new(Vec3::new(0.0, 0.0, 2.0), Quat::IDENTITY, Vec3::splat(2.0));
    // Grandchild: translate (1, 0, 0), rotate 30° about X.
    let g = Transform::new(
        Vec3::new(1.0, 0.0, 0.0),
        Quat::from_rotation_x(30_f32.to_radians()),
        Vec3::ONE,
    );
    let parent = scene.add_node("parent", None, p, None).expect("parent");
    let child = scene
        .add_node("child", Some(parent), c, None)
        .expect("child");
    let grandchild = scene
        .add_node("grandchild", Some(child), g, None)
        .expect("grandchild");

    let expected = p.to_mat4() * c.to_mat4() * g.to_mat4();
    assert_mat_close(scene.world_matrix(grandchild), expected, 1e-5);
    assert_mat_close(scene.world_matrix(child), p.to_mat4() * c.to_mat4(), 1e-5);
    assert_mat_close(scene.world_matrix(parent), p.to_mat4(), 1e-5);

    // Hand computation of the grandchild origin: G gives (1, 0, 0); C scales by 2 and
    // shifts by (0, 0, 2) → (2, 0, 2); P rotates +90° about Y ((x, z) → (z, −x)) →
    // (2, 0, −2), then shifts by (1, 0, 0) → (3, 0, −2).
    let origin = scene.world_matrix(grandchild).transform_point3(Vec3::ZERO);
    assert_vec_close(origin, Vec3::new(3.0, 0.0, -2.0), 1e-5);
}

// AC3: the draw list holds exactly the visible nodes with meshes, in insertion order,
// with their world matrices; an invisible node hides its whole subtree.
#[test]
fn draw_list_has_visible_mesh_nodes_in_insertion_order() {
    let mut scene = Scene::new(camera());
    let cube = scene.add_mesh(unit_cube());
    let t = |x: f32| Transform::from_translation(Vec3::new(x, 0.0, 0.0));

    let a = scene.add_node("a", None, t(1.0), Some(cube)).expect("a");
    let group = scene.add_node("group", None, t(10.0), None).expect("group");
    let c = scene
        .add_node("c", Some(group), t(2.0), Some(cube))
        .expect("c");
    let d = scene.add_node("d", Some(c), t(3.0), Some(cube)).expect("d");
    let hidden = scene
        .add_node("hidden", None, t(20.0), Some(cube))
        .expect("hidden");
    let _under_hidden = scene
        .add_node("under_hidden", Some(hidden), t(1.0), Some(cube))
        .expect("under_hidden");
    let e = scene.add_node("e", None, t(-5.0), Some(cube)).expect("e");
    scene.node_mut(hidden).visible = false;

    let list = scene.draw_list();
    assert_eq!(nodes_of(&list), vec![a, c, d, e]);
    for item in &list {
        assert_eq!(item.mesh, cube);
    }
    // World matrices: pure translations accumulated along the chain.
    let expected_x = [1.0, 12.0, 15.0, -5.0];
    for (item, x) in list.iter().zip(expected_x) {
        assert_mat_close(
            item.world,
            Mat4::from_translation(Vec3::new(x, 0.0, 0.0)),
            1e-6,
        );
    }

    // Hiding the group hides c and its child d.
    scene.node_mut(group).visible = false;
    assert_eq!(nodes_of(&scene.draw_list()), vec![a, e]);

    // Showing the group again but hiding only c hides c and d.
    scene.node_mut(group).visible = true;
    scene.node_mut(c).visible = false;
    assert_eq!(nodes_of(&scene.draw_list()), vec![a, e]);

    // Hiding only the leaf d keeps c.
    scene.node_mut(c).visible = true;
    scene.node_mut(d).visible = false;
    assert_eq!(nodes_of(&scene.draw_list()), vec![a, c, e]);
}

// AC3: nodes start visible, and nodes without meshes never appear.
#[test]
fn draw_list_skips_nodes_without_mesh() {
    let mut scene = Scene::new(camera());
    let empty = scene
        .add_node("empty", None, Transform::IDENTITY, None)
        .expect("empty");
    assert!(scene.node(empty).visible, "new nodes are visible");
    assert!(scene.draw_list().is_empty());

    let cube = scene.add_mesh(unit_cube());
    let boxed = scene
        .add_node("box", Some(empty), Transform::IDENTITY, Some(cube))
        .expect("box");
    assert_eq!(nodes_of(&scene.draw_list()), vec![boxed]);
}

// AC4: two unit cubes at x = 0 and x = 3 have bounds (−0.5, −0.5, −0.5)..(3.5, 0.5, 0.5).
#[test]
fn bounds_of_two_unit_cubes() {
    let mut scene = Scene::new(camera());
    let cube = scene.add_mesh(unit_cube());
    scene
        .add_node("left", None, Transform::IDENTITY, Some(cube))
        .expect("left");
    scene
        .add_node(
            "right",
            None,
            Transform::from_translation(Vec3::new(3.0, 0.0, 0.0)),
            Some(cube),
        )
        .expect("right");

    let b = scene.bounds().expect("non-empty scene has bounds");
    assert_vec_close(b.min, Vec3::new(-0.5, -0.5, -0.5), 1e-6);
    assert_vec_close(b.max, Vec3::new(3.5, 0.5, 0.5), 1e-6);
}

// AC4: bounds use world matrices of nested nodes and ignore hidden nodes.
#[test]
fn bounds_follow_hierarchy_and_visibility() {
    let mut scene = Scene::new(camera());
    let cube = scene.add_mesh(unit_cube());
    // Parent scaled by 2 at y = 1; child cube at local (1, 0, 0) → world centre (2, 1, 0),
    // half size 1.
    let parent = scene
        .add_node(
            "parent",
            None,
            Transform::new(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::splat(2.0)),
            None,
        )
        .expect("parent");
    scene
        .add_node(
            "child",
            Some(parent),
            Transform::from_translation(Vec3::new(1.0, 0.0, 0.0)),
            Some(cube),
        )
        .expect("child");
    let far = scene
        .add_node(
            "far",
            None,
            Transform::from_translation(Vec3::new(100.0, 0.0, 0.0)),
            Some(cube),
        )
        .expect("far");
    scene.node_mut(far).visible = false;

    let b = scene.bounds().expect("bounds");
    assert_vec_close(b.min, Vec3::new(1.0, 0.0, -1.0), 1e-5);
    assert_vec_close(b.max, Vec3::new(3.0, 2.0, 1.0), 1e-5);
}

// AC4: an empty scene (and one with nothing to draw) has no bounds.
#[test]
fn bounds_of_empty_scene_is_none() {
    let mut scene = Scene::new(camera());
    assert_eq!(scene.bounds(), None);

    let cube = scene.add_mesh(unit_cube());
    scene
        .add_node("group", None, Transform::IDENTITY, None)
        .expect("group");
    let hidden = scene
        .add_node("hidden", None, Transform::IDENTITY, Some(cube))
        .expect("hidden");
    scene.node_mut(hidden).visible = false;
    assert_eq!(scene.bounds(), None);
}

// AC6: `find_node` returns the first node with the name, `None` for unknown names.
#[test]
fn find_node_returns_first_match() {
    let mut scene = Scene::new(camera());
    assert_eq!(scene.find_node("box"), None);

    let other = scene
        .add_node("other", None, Transform::IDENTITY, None)
        .expect("other");
    let first = scene
        .add_node("box", Some(other), Transform::IDENTITY, None)
        .expect("first box");
    let _second = scene
        .add_node("box", None, Transform::IDENTITY, None)
        .expect("second box");

    assert_eq!(scene.find_node("box"), Some(first));
    assert_eq!(scene.find_node("other"), Some(other));
    assert_eq!(scene.find_node("missing"), None);
    assert_eq!(scene.find_node("Box"), None, "names are case-sensitive");
    assert_eq!(scene.node(first).name, "box");
}

// AC7: draw list and bounds are identical across repeated calls and across identically
// built scenes.
#[test]
fn draw_list_and_bounds_are_deterministic() {
    let build = || {
        let mut scene = Scene::new(camera());
        let cube = scene.add_mesh(unit_cube());
        let mut parent = None;
        for i in 0..40_u8 {
            let x = f32::from(i) * 0.7 - 10.0;
            let local = Transform::new(
                Vec3::new(x, f32::from(i % 3), 0.0),
                Quat::from_rotation_y(f32::from(i) * 0.3),
                Vec3::splat(1.0 + f32::from(i % 4) * 0.1),
            );
            let mesh = (i % 5 != 0).then_some(cube);
            let id = scene
                .add_node(format!("n{}", i % 7), parent, local, mesh)
                .expect("node");
            // Every fourth node starts a new root chain.
            parent = if i % 4 == 3 { None } else { Some(id) };
        }
        scene
    };

    let scene = build();
    let first = scene.draw_list();
    assert!(first.len() > 10);
    for _ in 0..5 {
        assert_eq!(scene.draw_list(), first);
        assert_eq!(scene.bounds(), scene.bounds());
    }
    let b = scene.bounds().expect("bounds");
    assert_eq!(scene.bounds(), Some(b));

    // Insertion order: node IDs strictly increase along the draw list.
    let ids = nodes_of(&first);
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "order {ids:?}");

    let other = build();
    assert_eq!(other.draw_list(), first);
    assert_eq!(other.bounds(), Some(b));
}

// ---------------------------------------------------------------------------------------
// Issue #121: node roles and the orthographic cutaway facing test
// ---------------------------------------------------------------------------------------

const NORTH: NodeRole = NodeRole::Wall(Wall::North);
const SOUTH: NodeRole = NodeRole::Wall(Wall::South);
const EAST: NodeRole = NodeRole::Wall(Wall::East);
const WEST: NodeRole = NodeRole::Wall(Wall::West);
const ALL_ROLES: [NodeRole; 6] = [
    NodeRole::Object,
    NORTH,
    SOUTH,
    EAST,
    WEST,
    NodeRole::Ceiling,
];

/// Asserts that exactly the roles in `want` are cut away for this world matrix and view.
fn assert_cut_away(world: Mat4, forward: Vec3, want: &[NodeRole], what: &str) {
    for role in ALL_ROLES {
        assert_eq!(
            role.is_cut_away(&world, forward),
            want.contains(&role),
            "{what}: {role:?}, forward {forward:?}"
        );
    }
}

// #121 AC1: outward normals are North −Z, South +Z, East +X, West −X, Ceiling +Y.
#[test]
fn outward_normals_of_walls_and_ceiling() {
    let table = [
        (NORTH, Vec3::new(0.0, 0.0, -1.0)),
        (SOUTH, Vec3::new(0.0, 0.0, 1.0)),
        (EAST, Vec3::new(1.0, 0.0, 0.0)),
        (WEST, Vec3::new(-1.0, 0.0, 0.0)),
        (NodeRole::Ceiling, Vec3::new(0.0, 1.0, 0.0)),
    ];
    for (role, normal) in table {
        assert_eq!(role.outward_normal(), Some(normal), "{role:?}");
    }
}

// #121 AC1: the default role is `Object`, nodes from `add_node` have it, and it has no
// outward normal.
#[test]
fn added_nodes_are_objects_without_outward_normal() {
    assert_eq!(NodeRole::default(), NodeRole::Object);
    let mut scene = Scene::new(camera());
    let cube = scene.add_mesh(unit_cube());
    // A wall-like name does not matter: only the generator part role does.
    let group = scene
        .add_node("room", None, Transform::IDENTITY, None)
        .expect("group");
    let part = scene
        .add_node(
            "room/wall_east",
            Some(group),
            Transform::IDENTITY,
            Some(cube),
        )
        .expect("part");
    for id in [group, part] {
        let role = scene.node(id).role;
        assert_eq!(role, NodeRole::Object);
        assert_eq!(role.outward_normal(), None);
    }
}

// #121 AC2: identity world. The elevation (from +X) cuts only the east wall, the plan only
// the ceiling, `Object` never. The length of `forward` does not matter.
#[test]
fn cut_away_with_identity_world() {
    let world = Mat4::IDENTITY;
    assert_cut_away(world, Vec3::NEG_X, &[EAST], "elevation");
    assert_cut_away(world, Vec3::NEG_Y, &[NodeRole::Ceiling], "plan");
    assert_cut_away(world, 8.0 * Vec3::NEG_X, &[EAST], "long forward");
    assert_cut_away(world, 0.01 * Vec3::NEG_X, &[EAST], "short forward");
}

// #121 AC2: rotated and translated rooms. Yaw 90° turns +Z to +X, so the south wall faces
// the viewer at +X. Yaw 30°: east has dot cos 30° = 0.87 and south sin 30° = 0.5.
#[test]
fn cut_away_follows_room_rotation() {
    let turned = Mat4::from_rotation_translation(yaw_deg(90.0), Vec3::new(3.0, 0.0, -2.0));
    assert_cut_away(turned, Vec3::NEG_X, &[SOUTH], "yaw 90");
    let oblique = Mat4::from_rotation_translation(yaw_deg(30.0), Vec3::new(3.0, 0.0, -2.0));
    assert_cut_away(oblique, Vec3::NEG_X, &[EAST, SOUTH], "yaw 30");
}

// #121 AC2 (threshold from the scope): an edge-on wall stays. The south wall has dot
// sin 1° = 0.0175 < 0.02 at yaw 1° and sin 2° = 0.0349 > 0.02 at yaw 2°.
#[test]
fn cut_away_threshold_keeps_edge_on_walls() {
    assert_eq!(CUTAWAY_MIN_DOT, 0.02);
    let yaw = |deg: f32| Mat4::from_quat(yaw_deg(deg));
    assert_cut_away(yaw(1.0), Vec3::NEG_X, &[EAST], "yaw 1");
    assert_cut_away(yaw(2.0), Vec3::NEG_X, &[EAST, SOUTH], "yaw 2");
}

// #121 AC2: non-uniform scale. With identity rotation only the east wall is cut away. With
// the scale applied after the rotation, the normal must use the inverse-transpose: for
// S = (4, 1, 1) and yaw 2° the south normal (sin 2°, 0, cos 2°) becomes
// (sin 2° / 4, 0, cos 2°), dot 0.0087 < 0.02, so the wall stays. (Transforming the normal
// like a direction would give dot 0.138 and cut it.)
#[test]
fn cut_away_with_non_uniform_scale() {
    let scale = Mat4::from_scale(Vec3::new(2.0, 1.0, 0.5));
    assert_cut_away(scale, Vec3::NEG_X, &[EAST], "scale (2, 1, 0.5)");
    let sheared = Mat4::from_scale(Vec3::new(4.0, 1.0, 1.0)) * Mat4::from_quat(yaw_deg(2.0));
    assert_cut_away(sheared, Vec3::NEG_X, &[EAST], "scale after yaw 2");
}

// #121 AC2 and interface sketch: a zero or non-finite `forward` and a zero-scale world cut
// nothing.
#[test]
fn degenerate_input_cuts_nothing() {
    for forward in [
        Vec3::ZERO,
        Vec3::NAN,
        Vec3::new(f32::NEG_INFINITY, 0.0, 0.0),
    ] {
        assert_cut_away(Mat4::IDENTITY, forward, &[], "degenerate forward");
    }
    for forward in [Vec3::NEG_X, Vec3::NEG_Y, Vec3::ZERO] {
        assert_cut_away(Mat4::ZERO, forward, &[], "zero world");
    }
}
