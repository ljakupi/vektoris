//! Integration tests for issue #9: instantiating imported glTF models with
//! `Scene::add_model`.
//!
//! Expected values come from the glTF JSON of the Khronos conformance samples in
//! `tests/conformance/` (SimpleMeshes: two unnamed root nodes sharing mesh 0, the second
//! translated by (1, 0, 0); Box: unnamed root node with a -90 degree X rotation matrix and
//! an unnamed child drawing a ±0.5 cube), from models built in code, and from hand
//! computation.
//!
//! Naming rule (issue #9): group node `name`; model nodes `"{name}/{gltf node name}"` or
//! `"{name}/node_{index}"` when unnamed; a node with several meshes draws its first mesh
//! itself and gets one child per extra mesh named `"{node name}#{k}"`, where `{node name}`
//! is the scene name of that node and `k` (1, 2, ...) is the mesh's position in the
//! node's mesh list.

use std::collections::BTreeSet;

use vektoris_assets::gltf_import::{ImportedModel, ImportedNode, import_gltf};
use vektoris_camera::{Camera, Lens};
use vektoris_core::color::LinearRgb;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_scene::{MeshId, NodeId, Scene};

const EPS: f32 = 1e-5;

fn camera() -> Camera {
    Camera::look_at(Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO, Lens::default()).expect("valid look-at")
}

fn import(relative: &str) -> ImportedModel {
    let path = vektoris_testkit::paths::fixture(format!("conformance/{relative}"));
    match import_gltf(&path) {
        Ok(model) => model,
        Err(e) => panic!("importing {} failed: {e}", path.display()),
    }
}

/// A triangle whose bounds start at x = `x0` (so each test mesh is identifiable by
/// `bounds().min.x`).
fn triangle(x0: f32) -> Mesh {
    Mesh::new(
        vec![
            Vec3::new(x0, 0.0, 0.0),
            Vec3::new(x0 + 1.0, 0.0, 0.0),
            Vec3::new(x0, 1.0, 0.0),
        ],
        vec![0, 1, 2],
        LinearRgb {
            r: 0.5,
            g: 0.5,
            b: 0.5,
        },
    )
    .expect("valid triangle")
}

/// The `NodeId` a scene assigns to its `n`-th node (0-based), taken from a reference scene.
fn nth_node_id(n: usize) -> NodeId {
    let mut reference = Scene::new(camera());
    let mut last = None;
    for _ in 0..=n {
        last = Some(
            reference
                .add_node("ref", None, Transform::IDENTITY, None)
                .expect("root node"),
        );
    }
    last.expect("at least one node")
}

/// The `MeshId` a scene assigns to its `n`-th mesh (0-based), taken from a reference scene.
fn nth_mesh_id(n: usize) -> MeshId {
    let mut reference = Scene::new(camera());
    let mut last = None;
    for _ in 0..=n {
        last = Some(reference.add_mesh(triangle(0.0)));
    }
    last.expect("at least one mesh")
}

/// Number of nodes in `scene`, measured by the ID the next added node receives.
fn node_count(scene: &mut Scene) -> NodeId {
    scene
        .add_node("probe", None, Transform::IDENTITY, None)
        .expect("root node")
}

/// Number of meshes in `scene`, measured by the ID the next added mesh receives.
fn mesh_count(scene: &mut Scene) -> MeshId {
    scene.add_mesh(triangle(0.0))
}

fn find(scene: &Scene, name: &str) -> NodeId {
    scene
        .find_node(name)
        .unwrap_or_else(|| panic!("no node named {name:?}"))
}

fn assert_vec_close(got: Vec3, expected: Vec3, what: &str) {
    assert!(
        (got - expected).abs().max_element() <= EPS,
        "{what}: got {got:?}, expected {expected:?}"
    );
}

fn assert_aabb_close(got: Aabb, expected: Aabb, what: &str) {
    assert_vec_close(got.min, expected.min, &format!("{what} min"));
    assert_vec_close(got.max, expected.max, &format!("{what} max"));
}

fn assert_mat_close(got: Mat4, expected: Mat4, what: &str) {
    let (g, e) = (got.to_cols_array(), expected.to_cols_array());
    for i in 0..16 {
        assert!(
            (g[i] - e[i]).abs() <= EPS,
            "{what} element {i}: got {got:?}, expected {expected:?}"
        );
    }
}

fn node(name: Option<&str>, parent: Option<usize>, children: Vec<usize>) -> ImportedNode {
    ImportedNode {
        name: name.map(str::to_owned),
        parent,
        children,
        local: Transform::IDENTITY,
        meshes: Vec::new(),
    }
}

/// A model built in code (all indices hand-chosen):
///
/// - meshes 0..4: triangles with `bounds().min.x` = 0, 10, 20, 30
/// - node 0 `"body"`: root, translation (1, 0, 0), meshes [0], children [1, 2]
/// - node 1 `"wheel"`: translation (0, 0, 2), meshes [1, 2, 3] (several primitives)
/// - node 2 unnamed: no mesh
/// - node 3 unnamed: root, translation (0, 5, 0), meshes [0, 1]
fn rig() -> ImportedModel {
    let mut body = node(Some("body"), None, vec![1, 2]);
    body.local = Transform::from_translation(Vec3::new(1.0, 0.0, 0.0));
    body.meshes = vec![0];
    let mut wheel = node(Some("wheel"), Some(0), Vec::new());
    wheel.local = Transform::from_translation(Vec3::new(0.0, 0.0, 2.0));
    wheel.meshes = vec![1, 2, 3];
    let empty = node(None, Some(0), Vec::new());
    let mut lone = node(None, None, Vec::new());
    lone.local = Transform::from_translation(Vec3::new(0.0, 5.0, 0.0));
    lone.meshes = vec![0, 1];
    ImportedModel {
        meshes: vec![
            triangle(0.0),
            triangle(10.0),
            triangle(20.0),
            triangle(30.0),
        ],
        nodes: vec![body, wheel, empty, lone],
        roots: vec![0, 3],
        warnings: Vec::new(),
    }
}

/// Index of the source mesh (0..4 in [`rig`]) a scene mesh was copied from.
fn rig_source(scene: &Scene, mesh: MeshId) -> usize {
    let x0 = scene.mesh(mesh).bounds().min.x;
    let index = (x0 / 10.0).round();
    assert!(
        (x0 - index * 10.0).abs() <= EPS && (0.0..4.0).contains(&index),
        "mesh {mesh:?} with min.x {x0} is not one of the rig meshes"
    );
    index as usize
}

// AC1: adding SimpleMeshes adds 1 shared mesh and 3 nodes (group + 2); both mesh nodes
// reference the same MeshId.
#[test]
fn simple_meshes_adds_one_shared_mesh_and_three_nodes() {
    let model = import("SimpleMeshes/SimpleMeshes.gltf");
    let mut scene = Scene::new(camera());
    let group = scene
        .add_model(&model, "simple", None, Transform::IDENTITY)
        .expect("add_model");

    assert_eq!(group, nth_node_id(0), "the group is the first node added");
    assert_eq!(scene.node(group).mesh, None, "the group draws nothing");

    let items = scene.draw_list();
    assert_eq!(items.len(), 2, "two mesh nodes: {items:?}");
    assert_eq!(items[0].mesh, items[1].mesh, "both nodes share one mesh");
    assert_ne!(items[0].node, items[1].node);

    // Exactly 3 nodes (IDs 0..3) and 1 mesh (ID 0) were added.
    assert_eq!(node_count(&mut scene), nth_node_id(3), "3 nodes added");
    assert_eq!(mesh_count(&mut scene), nth_mesh_id(1), "1 mesh added");

    // Node 1 of SimpleMeshes is translated by (1, 0, 0); node 0 is at the origin.
    let mut translations: Vec<f32> = items.iter().map(|i| i.world.w_axis.x).collect();
    translations.sort_by(f32::total_cmp);
    assert!(
        (translations[0] - 0.0).abs() <= EPS && (translations[1] - 1.0).abs() <= EPS,
        "world x translations {translations:?}, expected [0, 1]"
    );
}

// AC2: bounds of Box with an identity root equal ImportedModel::bounds() (±0.5 cube).
#[test]
fn box_bounds_identity_root_match_imported_bounds() {
    let model = import("Box/Box.glb");
    let expected = model.bounds().expect("Box has a mesh");
    // Hand check of the reference: the cube is ±0.5 and the -90 degree X rotation keeps it.
    assert_aabb_close(
        expected,
        Aabb {
            min: Vec3::splat(-0.5),
            max: Vec3::splat(0.5),
        },
        "ImportedModel::bounds",
    );

    let mut scene = Scene::new(camera());
    scene
        .add_model(&model, "box", None, Transform::IDENTITY)
        .expect("add_model");
    let got = scene.bounds().expect("scene has a mesh");
    assert_aabb_close(got, expected, "Scene::bounds");
}

// AC2: a root translation of (2, 0, 0) shifts the bounds by 2 in x.
#[test]
fn box_bounds_shift_with_root_translation() {
    let model = import("Box/Box.glb");
    let mut scene = Scene::new(camera());
    let group = scene
        .add_model(
            &model,
            "box",
            None,
            Transform::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        )
        .expect("add_model");
    let got = scene.bounds().expect("scene has a mesh");
    assert_aabb_close(
        got,
        Aabb {
            min: Vec3::new(1.5, -0.5, -0.5),
            max: Vec3::new(2.5, 0.5, 0.5),
        },
        "Scene::bounds",
    );
    assert_mat_close(
        scene.world_matrix(group),
        Mat4::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        "group world matrix",
    );
}

// AC2 (interface): the group is placed under `parent`, and `root` is relative to it.
#[test]
fn box_under_parent_combines_parent_and_root() {
    let model = import("Box/Box.glb");
    let mut scene = Scene::new(camera());
    let parent = scene
        .add_node(
            "stage",
            None,
            Transform::from_translation(Vec3::new(0.0, 0.0, 3.0)),
            None,
        )
        .expect("parent node");
    let group = scene
        .add_model(
            &model,
            "box",
            Some(parent),
            Transform::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        )
        .expect("add_model");
    assert_eq!(scene.node(group).parent, Some(parent));
    let got = scene.bounds().expect("scene has a mesh");
    assert_aabb_close(
        got,
        Aabb {
            min: Vec3::new(1.5, -0.5, 2.5),
            max: Vec3::new(2.5, 0.5, 3.5),
        },
        "Scene::bounds",
    );
}

// AC3: unnamed glTF nodes are named "{name}/node_{index}" and keep their hierarchy
// (Box: node 0 is the root, node 1 its child drawing the mesh).
#[test]
fn unnamed_conformance_nodes_follow_naming_rule() {
    let model = import("Box/Box.glb");
    let mut scene = Scene::new(camera());
    let group = scene
        .add_model(&model, "crate", None, Transform::IDENTITY)
        .expect("add_model");
    assert_eq!(scene.node(group).name, "crate");

    let n0 = find(&scene, "crate/node_0");
    let n1 = find(&scene, "crate/node_1");
    assert_eq!(scene.node(n0).parent, Some(group));
    assert_eq!(scene.node(n1).parent, Some(n0));
    assert_eq!(scene.node(n0).mesh, None, "Box node 0 has no mesh");
    assert!(scene.node(n1).mesh.is_some(), "Box node 1 draws the mesh");

    // Box node 0's matrix is a -90 degree rotation about X: column-major
    // [1,0,0,0, 0,0,-1,0, 0,1,0,0, 0,0,0,1].
    let expected = Mat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    assert_mat_close(scene.node(n0).local.to_mat4(), expected, "node_0 local");
    assert_mat_close(scene.world_matrix(n1), expected, "node_1 world");

    assert_eq!(
        node_count(&mut scene),
        nth_node_id(3),
        "only the group and the two model nodes were added"
    );
}

// AC3: SimpleMeshes' two unnamed roots become "{name}/node_0" and "{name}/node_1" under
// the group.
#[test]
fn simple_meshes_node_names() {
    let model = import("SimpleMeshes/SimpleMeshes.gltf");
    let mut scene = Scene::new(camera());
    let group = scene
        .add_model(&model, "simple", None, Transform::IDENTITY)
        .expect("add_model");
    assert_eq!(scene.node(group).name, "simple");
    let n0 = find(&scene, "simple/node_0");
    let n1 = find(&scene, "simple/node_1");
    assert_eq!(scene.node(n0).parent, Some(group));
    assert_eq!(scene.node(n1).parent, Some(group));
    assert_mat_close(
        scene.world_matrix(n1),
        Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0)),
        "node_1 world",
    );
}

// AC3: named nodes use the glTF name, unnamed ones their index; extra meshes get
// "#k" children of the node.
#[test]
fn named_unnamed_and_multi_mesh_names() {
    let model = rig();
    let mut scene = Scene::new(camera());
    let group = scene
        .add_model(&model, "rig", None, Transform::IDENTITY)
        .expect("add_model");
    assert_eq!(scene.node(group).name, "rig");

    let body = find(&scene, "rig/body");
    let wheel = find(&scene, "rig/wheel");
    let empty = find(&scene, "rig/node_2");
    let lone = find(&scene, "rig/node_3");
    let wheel1 = find(&scene, "rig/wheel#1");
    let wheel2 = find(&scene, "rig/wheel#2");
    let lone1 = find(&scene, "rig/node_3#1");

    assert_eq!(scene.node(body).parent, Some(group));
    assert_eq!(scene.node(wheel).parent, Some(body));
    assert_eq!(scene.node(empty).parent, Some(body));
    assert_eq!(scene.node(lone).parent, Some(group));
    assert_eq!(scene.node(wheel1).parent, Some(wheel));
    assert_eq!(scene.node(wheel2).parent, Some(wheel));
    assert_eq!(scene.node(lone1).parent, Some(lone));

    for absent in [
        "rig/node_0",
        "rig/node_1",
        "rig/wheel#0",
        "rig/wheel#3",
        "rig/body#1",
        "rig/node_2#1",
        "rig/node_3#0",
        "rig/node_3#2",
    ] {
        assert_eq!(scene.find_node(absent), None, "unexpected node {absent:?}");
    }
    // group + 4 model nodes + 3 extra-mesh children.
    assert_eq!(node_count(&mut scene), nth_node_id(8), "8 nodes added");
}

// AC4: adding the same model twice under different names creates independent subtrees;
// hiding one leaves the other in the draw list.
#[test]
fn same_model_twice_gives_independent_subtrees() {
    let model = import("Box/Box.glb");
    let mut scene = Scene::new(camera());
    let a = scene
        .add_model(
            &model,
            "a",
            None,
            Transform::from_translation(Vec3::new(-2.0, 0.0, 0.0)),
        )
        .expect("add a");
    let b = scene
        .add_model(
            &model,
            "b",
            None,
            Transform::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        )
        .expect("add b");
    assert_ne!(a, b);
    assert_eq!(scene.node(a).name, "a");
    assert_eq!(scene.node(b).name, "b");

    let a_mesh = find(&scene, "a/node_1");
    let b_mesh = find(&scene, "b/node_1");
    assert_ne!(a_mesh, b_mesh);
    assert_eq!(scene.node(find(&scene, "a/node_0")).parent, Some(a));
    assert_eq!(scene.node(find(&scene, "b/node_0")).parent, Some(b));

    let items = scene.draw_list();
    assert_eq!(items.len(), 2, "both instances drawn: {items:?}");

    scene.node_mut(a).visible = false;
    let items = scene.draw_list();
    assert_eq!(items.len(), 1, "only b drawn: {items:?}");
    assert_eq!(items[0].node, b_mesh);
    assert_aabb_close(
        scene.bounds().expect("b is drawn"),
        Aabb {
            min: Vec3::new(1.5, -0.5, -0.5),
            max: Vec3::new(2.5, 0.5, 0.5),
        },
        "bounds with a hidden",
    );

    scene.node_mut(a).visible = true;
    scene.node_mut(b).visible = false;
    let items = scene.draw_list();
    assert_eq!(items.len(), 1, "only a drawn: {items:?}");
    assert_eq!(items[0].node, a_mesh);
}

// AC5: a glTF node with several primitives yields one draw item per primitive, with the
// node's world transform; meshes are added once and shared between nodes.
#[test]
fn multi_primitive_node_yields_one_draw_item_per_primitive() {
    let model = rig();
    let mut scene = Scene::new(camera());
    scene
        .add_model(&model, "rig", None, Transform::IDENTITY)
        .expect("add_model");

    let items = scene.draw_list();
    // body: 1, wheel: 3, node_3: 2.
    assert_eq!(items.len(), 6, "draw items: {items:?}");

    let expect = [
        ("rig/body", 0, Vec3::new(1.0, 0.0, 0.0)),
        ("rig/wheel", 1, Vec3::new(1.0, 0.0, 2.0)),
        ("rig/wheel#1", 2, Vec3::new(1.0, 0.0, 2.0)),
        ("rig/wheel#2", 3, Vec3::new(1.0, 0.0, 2.0)),
        ("rig/node_3", 0, Vec3::new(0.0, 5.0, 0.0)),
        ("rig/node_3#1", 1, Vec3::new(0.0, 5.0, 0.0)),
    ];
    let mut source_ids: [Option<MeshId>; 4] = [None; 4];
    for (name, source, translation) in expect {
        let id = find(&scene, name);
        let item = items
            .iter()
            .find(|i| i.node == id)
            .unwrap_or_else(|| panic!("{name} is not in the draw list"));
        assert_eq!(rig_source(&scene, item.mesh), source, "{name} mesh");
        assert_mat_close(
            item.world,
            Mat4::from_translation(translation),
            &format!("{name} world"),
        );
        // A mesh shared by several glTF nodes maps to one scene mesh.
        match source_ids[source] {
            Some(previous) => assert_eq!(previous, item.mesh, "{name} shares mesh {source}"),
            None => source_ids[source] = Some(item.mesh),
        }
    }
    let wheel = find(&scene, "rig/wheel#1");
    assert_mat_close(
        scene.node(wheel).local.to_mat4(),
        Mat4::IDENTITY,
        "extra-mesh child local",
    );
    let distinct: BTreeSet<MeshId> = items.iter().map(|i| i.mesh).collect();
    assert_eq!(distinct.len(), 4, "four distinct meshes drawn");
    assert_eq!(mesh_count(&mut scene), nth_mesh_id(4), "4 meshes added");
}
