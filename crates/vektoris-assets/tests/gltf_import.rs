//! Integration tests for issue #7: glTF static model import.
//!
//! Expected values come from the glTF JSON of the Khronos conformance samples in
//! `tests/conformance/` (pinned commit, see `samples.json`) and hand computation.

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use vektoris_assets::gltf_import::{ImportError, ImportedModel, ImportedNode, import_gltf};
use vektoris_core::Transform;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Mat3, Quat, Vec3};
use vektoris_core::mesh::Mesh;

const EPS: f32 = 1e-5;

fn conformance(relative: &str) -> PathBuf {
    vektoris_testkit::paths::fixture(format!("conformance/{relative}"))
}

fn import(relative: &str) -> ImportedModel {
    let path = conformance(relative);
    match import_gltf(&path) {
        Ok(model) => model,
        Err(e) => panic!("importing {} failed: {e}", path.display()),
    }
}

fn assert_vec3_near(actual: Vec3, expected: Vec3, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= EPS,
        "{what}: expected {expected:?}, got {actual:?}"
    );
}

fn assert_color_near(actual: LinearRgb, expected: [f32; 3], what: &str) {
    let got = [actual.r, actual.g, actual.b];
    assert!(
        got.iter()
            .zip(expected.iter())
            .all(|(a, e)| (a - e).abs() <= EPS),
        "{what}: expected {expected:?}, got {got:?}"
    );
}

fn assert_rotation_near(actual: Quat, expected: Quat, what: &str) {
    // Compare as matrices: q and -q are the same rotation.
    let a = Mat3::from_quat(actual).to_cols_array();
    let e = Mat3::from_quat(expected).to_cols_array();
    assert!(
        a.iter().zip(e.iter()).all(|(x, y)| (x - y).abs() <= EPS),
        "{what}: expected rotation matrix {e:?}, got {a:?}"
    );
}

/// Re-validates a mesh through the public constructor (AC5 "passes Mesh validation").
fn assert_mesh_valid(mesh: &Mesh, what: &str) {
    let rebuilt = Mesh::with_normals(
        mesh.positions().to_vec(),
        mesh.normals().to_vec(),
        mesh.indices().to_vec(),
        mesh.base_color(),
    );
    assert!(
        rebuilt.is_ok(),
        "{what}: mesh fails validation: {rebuilt:?}"
    );
    assert!(mesh.triangle_count() > 0, "{what}: mesh has no triangles");
    for (i, n) in mesh.normals().iter().enumerate() {
        assert!(
            (n.length() - 1.0).abs() <= 1e-4,
            "{what}: normal {i} is not unit length: {n:?}"
        );
    }
}

/// Every node reachable from the roots, with consistent parent/child links.
fn assert_hierarchy_consistent(model: &ImportedModel, what: &str) {
    for &r in &model.roots {
        assert!(r < model.nodes.len(), "{what}: root {r} out of range");
        assert_eq!(model.nodes[r].parent, None, "{what}: root {r} has a parent");
    }
    for (i, node) in model.nodes.iter().enumerate() {
        for &c in &node.children {
            assert!(c < model.nodes.len(), "{what}: child {c} out of range");
            assert_eq!(
                model.nodes[c].parent,
                Some(i),
                "{what}: child {c} of node {i} has the wrong parent"
            );
        }
        for &m in &node.meshes {
            assert!(m < model.meshes.len(), "{what}: mesh {m} out of range");
        }
    }
}

// AC2: Triangle: 1 node, 1 mesh with 3 vertices and 1 triangle.
#[test]
fn triangle_has_one_node_and_one_triangle_mesh() {
    let model = import("Triangle/Triangle.gltf");
    assert_eq!(model.nodes.len(), 1, "node count");
    assert_eq!(model.roots, vec![0], "roots");
    assert_eq!(model.meshes.len(), 1, "mesh count");
    assert_eq!(model.nodes[0].meshes, vec![0], "node 0 meshes");
    let mesh = &model.meshes[0];
    assert_eq!(mesh.positions().len(), 3, "vertex count");
    assert_eq!(mesh.triangle_count(), 1, "triangle count");
    // Triangle.bin: indices 0,1,2; positions (0,0,0), (1,0,0), (0,1,0).
    let idx = mesh.indices();
    let corners: Vec<Vec3> = idx.iter().map(|&i| mesh.positions()[i as usize]).collect();
    assert_vec3_near(corners[0], Vec3::new(0.0, 0.0, 0.0), "corner 0");
    assert_vec3_near(corners[1], Vec3::new(1.0, 0.0, 0.0), "corner 1");
    assert_vec3_near(corners[2], Vec3::new(0.0, 1.0, 0.0), "corner 2");
    assert!(model.warnings.is_empty(), "warnings: {:?}", model.warnings);
}

// AC2: Triangle has no NORMAL attribute; generated normals all equal the face normal
// (1,0,0) x (0,1,0) = +Z.
#[test]
fn triangle_generated_normals_equal_face_normal() {
    let model = import("Triangle/Triangle.gltf");
    let mesh = &model.meshes[0];
    assert_eq!(mesh.normals().len(), 3);
    for (i, n) in mesh.normals().iter().enumerate() {
        assert_vec3_near(*n, Vec3::Z, &format!("normal {i}"));
    }
}

// AC2: Triangle has no material: glTF default base colour is white.
#[test]
fn triangle_without_material_is_white() {
    let model = import("Triangle/Triangle.gltf");
    assert_color_near(model.meshes[0].base_color(), [1.0, 1.0, 1.0], "base colour");
}

// AC3: SimpleMeshes: two nodes share glTF mesh 0, imported once; the second node is
// translated by (1, 0, 0).
#[test]
fn simple_meshes_nodes_share_one_mesh() {
    let model = import("SimpleMeshes/SimpleMeshes.gltf");
    assert_eq!(model.nodes.len(), 2, "node count");
    assert_eq!(model.roots.len(), 2, "root count");
    assert_eq!(
        model.meshes.len(),
        1,
        "the shared glTF mesh is imported once"
    );
    let first = &model.nodes[model.roots[0]];
    let second = &model.nodes[model.roots[1]];
    assert_eq!(first.meshes.len(), 1, "first node meshes");
    assert_eq!(
        first.meshes, second.meshes,
        "both nodes point at the same mesh"
    );
    assert_vec3_near(first.local.translation, Vec3::ZERO, "first translation");
    assert_vec3_near(
        second.local.translation,
        Vec3::new(1.0, 0.0, 0.0),
        "second translation",
    );
    assert_rotation_near(second.local.rotation, Quat::IDENTITY, "second rotation");
    assert_vec3_near(second.local.scale, Vec3::ONE, "second scale");
    assert_hierarchy_consistent(&model, "SimpleMeshes");
}

// AC3 / scope: given NORMAL data (0,0,1) is used; SimpleMeshes has no material -> white.
#[test]
fn simple_meshes_uses_given_normals() {
    let model = import("SimpleMeshes/SimpleMeshes.gltf");
    let mesh = &model.meshes[0];
    for (i, n) in mesh.normals().iter().enumerate() {
        assert_vec3_near(*n, Vec3::Z, &format!("normal {i}"));
    }
    assert_color_near(mesh.base_color(), [1.0, 1.0, 1.0], "base colour");
}

// AC4 (bounds through the hierarchy): triangle spans [0,1]x[0,1]x{0}; drawn at the
// origin and at +1 x, the world bounds are [0,2]x[0,1]x{0}.
#[test]
fn simple_meshes_bounds_include_both_instances() {
    let model = import("SimpleMeshes/SimpleMeshes.gltf");
    let b = model.bounds().expect("model has meshes");
    assert_vec3_near(b.min, Vec3::new(0.0, 0.0, 0.0), "bounds min");
    assert_vec3_near(b.max, Vec3::new(2.0, 1.0, 0.0), "bounds max");
}

// AC4: Box root node matrix [1,0,0,0, 0,0,-1,0, 0,1,0,0, 0,0,0,1] (column-major) maps
// +Y to -Z and +Z to +Y: a -90 deg rotation about X, no translation, unit scale.
#[test]
fn box_root_matrix_decomposes_to_minus_90_about_x() {
    let model = import("Box/Box.glb");
    assert_eq!(model.nodes.len(), 2, "node count");
    assert_eq!(model.roots.len(), 1, "root count");
    let root_index = model.roots[0];
    let root = &model.nodes[root_index];
    assert_rotation_near(
        root.local.rotation,
        Quat::from_rotation_x(-FRAC_PI_2),
        "root rotation",
    );
    assert_vec3_near(root.local.translation, Vec3::ZERO, "root translation");
    assert_vec3_near(root.local.scale, Vec3::ONE, "root scale");
    // The rotation maps local +Y to world -Z (checked independently of quaternion sign).
    assert_vec3_near(root.local.rotation * Vec3::Y, -Vec3::Z, "rotated +Y");
    // Node 1 (the mesh node) is the root's only child.
    assert_eq!(root.children.len(), 1, "root children");
    let child = &model.nodes[root.children[0]];
    assert_eq!(child.parent, Some(root_index), "child parent");
    assert_eq!(child.meshes, vec![0], "child meshes");
    assert!(root.meshes.is_empty(), "root has no mesh");
    assert_eq!(model.meshes.len(), 1, "mesh count");
    assert_hierarchy_consistent(&model, "Box");
}

// AC4: Box world bounds are the unit cube +-0.5.
#[test]
fn box_bounds_are_unit_cube() {
    let model = import("Box/Box.glb");
    let b = model.bounds().expect("model has meshes");
    assert_vec3_near(b.min, Vec3::splat(-0.5), "bounds min");
    assert_vec3_near(b.max, Vec3::splat(0.5), "bounds max");
}

// Scope (base colour = baseColorFactor RGB): Box material "Red" is (0.8, 0, 0, 1).
#[test]
fn box_base_color_is_material_factor() {
    let model = import("Box/Box.glb");
    assert_color_near(model.meshes[0].base_color(), [0.8, 0.0, 0.0], "base colour");
    // Box.glb: 36 indices (12 triangles), 24 vertices.
    assert_eq!(model.meshes[0].triangle_count(), 12, "triangle count");
    assert_eq!(model.meshes[0].positions().len(), 24, "vertex count");
}

// AC4 (bounds semantics): world bounds compose parent * child transforms. Hand-built:
// parent = rotate +90 deg about Y then translate (10,0,0); child = translate (1,0,0);
// triangle (0,0,0),(1,0,0),(0,1,0). Child: (1,0,0),(2,0,0),(1,1,0). Ry(90) maps
// (x,y,z) -> (z,y,-x): (0,0,-1),(0,0,-2),(0,1,-1). Plus (10,0,0):
// min (10,0,-2), max (10,1,-1).
#[test]
fn bounds_compose_the_hierarchy() {
    let mesh = Mesh::new(
        vec![Vec3::ZERO, Vec3::X, Vec3::Y],
        vec![0, 1, 2],
        LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
    )
    .expect("valid triangle");
    let parent = ImportedNode {
        name: Some("parent".to_owned()),
        parent: None,
        children: vec![1],
        local: Transform::new(
            Vec3::new(10.0, 0.0, 0.0),
            Quat::from_rotation_y(FRAC_PI_2),
            Vec3::ONE,
        ),
        meshes: vec![],
    };
    let child = ImportedNode {
        name: Some("child".to_owned()),
        parent: Some(0),
        children: vec![],
        local: Transform::from_translation(Vec3::new(1.0, 0.0, 0.0)),
        meshes: vec![0],
    };
    let model = ImportedModel {
        meshes: vec![mesh],
        nodes: vec![parent, child],
        roots: vec![0],
        warnings: vec![],
    };
    let b = model.bounds().expect("model has meshes");
    assert_vec3_near(b.min, Vec3::new(10.0, 0.0, -2.0), "bounds min");
    assert_vec3_near(b.max, Vec3::new(10.0, 1.0, -1.0), "bounds max");
}

// Interface sketch: bounds() is None if there are no meshes.
#[test]
fn bounds_of_empty_model_is_none() {
    let model = ImportedModel {
        meshes: vec![],
        nodes: vec![ImportedNode {
            name: None,
            parent: None,
            children: vec![],
            local: Transform::IDENTITY,
            meshes: vec![],
        }],
        roots: vec![0],
        warnings: vec![],
    };
    assert!(model.bounds().is_none());
}

// AC5: BoxVertexColors imports; 1 node in the default scene, 1 primitive; meshes valid;
// vertex colours ignored and no material -> white.
#[test]
fn box_vertex_colors_imports() {
    let model = import("BoxVertexColors/BoxVertexColors.glb");
    assert_eq!(model.nodes.len(), 1, "node count");
    assert_eq!(model.roots, vec![0], "roots");
    assert_eq!(model.meshes.len(), 1, "mesh count");
    for (i, mesh) in model.meshes.iter().enumerate() {
        assert_mesh_valid(mesh, &format!("BoxVertexColors mesh {i}"));
    }
    assert_eq!(model.meshes[0].triangle_count(), 12, "triangle count");
    assert_color_near(model.meshes[0].base_color(), [1.0, 1.0, 1.0], "base colour");
    assert_hierarchy_consistent(&model, "BoxVertexColors");
}

// AC5: OrientationTest imports; its default scene lists 13 root nodes (no children),
// each with one single-primitive mesh; every mesh passes validation; names kept.
#[test]
fn orientation_test_imports() {
    let model = import("OrientationTest/OrientationTest.glb");
    assert_eq!(model.nodes.len(), 13, "node count");
    assert_eq!(model.roots.len(), 13, "root count");
    assert_eq!(model.meshes.len(), 13, "mesh count");
    for (i, mesh) in model.meshes.iter().enumerate() {
        assert_mesh_valid(mesh, &format!("OrientationTest mesh {i}"));
    }
    for (i, node) in model.nodes.iter().enumerate() {
        assert!(node.children.is_empty(), "node {i} children");
        assert_eq!(node.meshes.len(), 1, "node {i} meshes");
    }
    let names: BTreeSet<&str> = model
        .nodes
        .iter()
        .map(|n| {
            n.name
                .as_deref()
                .expect("every OrientationTest node is named")
        })
        .collect();
    let expected: BTreeSet<&str> = [
        "ArrowX1", "ArrowX2", "ArrowY1", "ArrowY2", "ArrowZ1", "ArrowZ2", "BaseCube", "TargetX1",
        "TargetX2", "TargetY1", "TargetY2", "TargetZ1", "TargetZ2",
    ]
    .into_iter()
    .collect();
    assert_eq!(names, expected, "node names");
    assert_hierarchy_consistent(&model, "OrientationTest");
}

// AC5 / scope (TRS or matrix): OrientationTest node "ArrowX2" has a matrix with
// translation (-5,0,0) and a +5 deg rotation about X (cos 5 = 0.9961947,
// sin 5 = 0.0871557); "ArrowY1" has TRS translation (0,5,0).
#[test]
fn orientation_test_node_transforms() {
    let model = import("OrientationTest/OrientationTest.glb");
    let node = |name: &str| -> &ImportedNode {
        model
            .nodes
            .iter()
            .find(|n| n.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("node {name} missing"))
    };
    let x2 = node("ArrowX2");
    assert_vec3_near(x2.local.translation, Vec3::new(-5.0, 0.0, 0.0), "ArrowX2 t");
    assert_rotation_near(
        x2.local.rotation,
        Quat::from_rotation_x(5.0_f32.to_radians()),
        "ArrowX2 r",
    );
    let y1 = node("ArrowY1");
    assert_vec3_near(y1.local.translation, Vec3::new(0.0, 5.0, 0.0), "ArrowY1 t");
}

// AC6: a non-existent path returns ImportError::Io.
#[test]
fn missing_file_is_io_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("does_not_exist.glb");
    match import_gltf(&path) {
        Err(ImportError::Io { .. }) => {}
        other => panic!("expected ImportError::Io, got {other:?}"),
    }
}

// AC6: the first 100 bytes of Box.glb return ImportError::Gltf without panicking.
#[test]
fn truncated_glb_is_gltf_error() {
    let bytes = std::fs::read(conformance("Box/Box.glb")).expect("read Box.glb");
    assert!(bytes.len() > 100, "Box.glb is larger than 100 bytes");
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("truncated.glb");
    std::fs::write(&path, &bytes[..100]).expect("write truncated file");
    match import_gltf(&path) {
        Err(ImportError::Gltf(_)) => {}
        other => panic!("expected ImportError::Gltf, got {other:?}"),
    }
}

// Scope: non-indexed TRIANGLES primitives get sequential indices; a LINES primitive is
// skipped and reported in `warnings`. Hand-built .gltf with an external .bin holding
// three positions (0,0,0), (1,0,0), (0,1,0).
#[test]
fn non_indexed_triangles_and_skipped_lines() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut bin = Vec::new();
    for v in [0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
        bin.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(dir.path().join("tri.bin"), &bin).expect("write bin");
    let json = r#"{
  "asset": { "version": "2.0" },
  "scene": 0,
  "scenes": [ { "nodes": [0] } ],
  "nodes": [ { "mesh": 0 } ],
  "meshes": [ { "primitives": [
    { "attributes": { "POSITION": 0 } },
    { "attributes": { "POSITION": 0 }, "mode": 1 }
  ] } ],
  "buffers": [ { "uri": "tri.bin", "byteLength": 36 } ],
  "bufferViews": [ { "buffer": 0, "byteOffset": 0, "byteLength": 36 } ],
  "accessors": [ { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                   "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] } ]
}"#;
    let path = dir.path().join("tri.gltf");
    std::fs::write(&path, json).expect("write gltf");
    let model = match import_gltf(&path) {
        Ok(m) => m,
        Err(e) => panic!("import failed: {e}"),
    };
    assert_eq!(
        model.meshes.len(),
        1,
        "only the triangle primitive is imported"
    );
    assert_eq!(model.meshes[0].indices(), &[0, 1, 2], "sequential indices");
    assert_eq!(model.nodes[0].meshes, vec![0], "node meshes");
    assert!(
        !model.warnings.is_empty(),
        "the skipped LINES primitive is reported in warnings"
    );
}

// AC7: importing the same file twice gives identical results. Debug output of f32 is
// round-trip exact, so equal Debug strings mean bit-identical data.
#[test]
fn import_is_deterministic() {
    for file in [
        "OrientationTest/OrientationTest.glb",
        "Box/Box.glb",
        "SimpleMeshes/SimpleMeshes.gltf",
    ] {
        let a = import(file);
        let b = import(file);
        assert_eq!(a.meshes, b.meshes, "{file}: meshes differ");
        assert_eq!(
            format!("{a:?}"),
            format!("{b:?}"),
            "{file}: imported models differ"
        );
    }
}
