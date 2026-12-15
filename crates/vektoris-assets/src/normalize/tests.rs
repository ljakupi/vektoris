//! Unit tests for issue #15: `Normalization::root_transform` and `Normalization::apply`.
//!
//! Expected values are hand-computed from the issue's definition
//! `root = T(offset_m) · R(up→+Y, forward→+Z) · S(scale)` in a right-handed frame.
//! For `up: +z, forward: -y` the rotation maps source (x, y, z) to (x, z, -y).

use vektoris_core::Transform;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Mat4, Vec3};
use vektoris_core::mesh::Mesh;

use super::{Axis, Normalization};
use crate::catalog::CatalogError;
use crate::gltf_import::{ImportedModel, ImportedNode};

const EPS: f32 = 1e-6;

fn norm(scale: f32, up: Axis, forward: Axis, offset_m: [f32; 3]) -> Normalization {
    Normalization {
        scale,
        up,
        forward,
        offset_m,
    }
}

fn assert_vec3_near(actual: Vec3, expected: Vec3, eps: f32, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "{what}: expected {expected:?}, got {actual:?}"
    );
}

fn assert_mat4_near(actual: Mat4, expected: Mat4, eps: f32, what: &str) {
    let (a, e) = (actual.to_cols_array(), expected.to_cols_array());
    for i in 0..16 {
        assert!(
            (a[i] - e[i]).abs() <= eps,
            "{what}: element {i}: expected {expected:?}, got {actual:?}"
        );
    }
}

// AC5: a Blender-style source (up +z, forward -y) maps onto Vektoris axes:
// source +Z -> +Y, source -Y -> +Z, source +X -> +X.
#[test]
fn blender_axes_map_to_vektoris_axes() {
    let t = norm(1.0, Axis::PosZ, Axis::NegY, [0.0; 3])
        .root_transform()
        .expect("up +z / forward -y is valid");
    for (source, expected) in [
        (Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        (Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
    ] {
        assert_vec3_near(
            t.transform_point(source),
            expected,
            EPS,
            &format!("transform_point({source:?})"),
        );
        assert_vec3_near(
            t.to_mat4().transform_point3(source),
            expected,
            EPS,
            &format!("to_mat4 * {source:?}"),
        );
    }
}

// AC5: scale and offset_m apply in T · R · S order. Source point (1, 0, 1) with
// scale 2, offset (1, 2, 3), up +z, forward -y:
// S -> (2, 0, 2); R (x, y, z) -> (x, z, -y) gives (2, 2, 0); T -> (3, 4, 3).
#[test]
fn scale_then_rotate_then_translate() {
    let t = norm(2.0, Axis::PosZ, Axis::NegY, [1.0, 2.0, 3.0])
        .root_transform()
        .expect("valid normalisation");
    assert_vec3_near(t.scale, Vec3::splat(2.0), EPS, "scale");
    assert_vec3_near(t.translation, Vec3::new(1.0, 2.0, 3.0), EPS, "translation");
    assert_vec3_near(
        t.transform_point(Vec3::new(1.0, 0.0, 1.0)),
        Vec3::new(3.0, 4.0, 3.0),
        1e-5,
        "transform_point(1, 0, 1)",
    );
    assert_vec3_near(
        t.transform_point(Vec3::ZERO),
        Vec3::new(1.0, 2.0, 3.0),
        1e-5,
        "origin maps to offset",
    );
}

// AC5: a source already in Vektoris axes (up +y, forward +z) gets no rotation.
#[test]
fn vektoris_axes_give_identity_rotation() {
    let t = norm(1.0, Axis::PosY, Axis::PosZ, [0.0; 3])
        .root_transform()
        .expect("valid normalisation");
    assert_mat4_near(t.to_mat4(), Mat4::IDENTITY, EPS, "root matrix");
}

// AC5: further axis pairs, hand-computed with R·(up) = +Y, R·(forward) = +Z and
// R·(up × forward) = +X (right-handed):
// - up +y, forward +x: +X -> +Z, +Y -> +Y, +Z -> -X.
// - up -y, forward -z: +X -> +X, +Y -> -Y, +Z -> -Z.
// - up +x, forward +y: +X -> +Y, +Y -> +Z, +Z -> +X.
#[test]
fn other_axis_pairs_are_proper_rotations() {
    let cases = [
        (
            Axis::PosY,
            Axis::PosX,
            [Vec3::Z, Vec3::Y, Vec3::NEG_X], // images of +X, +Y, +Z
        ),
        (Axis::NegY, Axis::NegZ, [Vec3::X, Vec3::NEG_Y, Vec3::NEG_Z]),
        (Axis::PosX, Axis::PosY, [Vec3::Y, Vec3::Z, Vec3::X]),
    ];
    for (up, forward, images) in cases {
        let t = norm(1.0, up, forward, [0.0; 3])
            .root_transform()
            .unwrap_or_else(|| panic!("up {up:?} / forward {forward:?} is valid"));
        for (source, expected) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().zip(images) {
            assert_vec3_near(
                t.transform_point(source),
                expected,
                EPS,
                &format!("up {up:?} forward {forward:?}: {source:?}"),
            );
        }
    }
}

// AC5: parallel `up` and `forward` (up +z, forward -z, and identical axes) give `None`;
// so does a scale that is not finite and > 0 (INVALID_NORMALIZATION rule in Scope).
#[test]
fn invalid_normalizations_have_no_root_transform() {
    for (up, forward) in [
        (Axis::PosZ, Axis::NegZ),
        (Axis::PosX, Axis::PosX),
        (Axis::NegY, Axis::PosY),
    ] {
        assert_eq!(
            norm(1.0, up, forward, [0.0; 3]).root_transform(),
            None,
            "up {up:?} / forward {forward:?} are parallel"
        );
    }
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            norm(scale, Axis::PosY, Axis::PosZ, [0.0; 3]).root_transform(),
            None,
            "scale {scale}"
        );
    }
}

/// A model with two roots (0: mesh 0, child 2; 1: no mesh) and one child (2: no mesh).
/// Mesh 0 is the triangle (0,0,0), (1,0,0), (0,0,1).
fn two_root_model() -> ImportedModel {
    let mesh = Mesh::new(
        vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ],
        vec![0, 1, 2],
        LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
    )
    .expect("valid triangle");
    ImportedModel {
        meshes: vec![mesh],
        nodes: vec![
            ImportedNode {
                name: Some("a".into()),
                parent: None,
                children: vec![2],
                local: Transform::IDENTITY,
                meshes: vec![0],
            },
            ImportedNode {
                name: Some("b".into()),
                parent: None,
                children: vec![],
                local: Transform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                meshes: vec![],
            },
            ImportedNode {
                name: None,
                parent: Some(0),
                children: vec![],
                local: Transform::from_translation(Vec3::new(0.0, 1.0, 0.0)),
                meshes: vec![],
            },
        ],
        roots: vec![0, 1],
        warnings: vec!["kept".into()],
    }
}

// AC5 / Scope: `apply` wraps the model in one new root node "normalize" carrying
// `root_transform()`; the old roots (in order) become its children and get it as parent;
// meshes and other nodes are unchanged. Bounds: the triangle under scale 2, up +z,
// forward -y, offset (1, 2, 3) maps (0,0,0) -> (1,2,3), (1,0,0) -> (3,2,3),
// (0,0,1) -> (1,4,3), so the bounds are min (1,2,3), max (3,4,3).
#[test]
fn apply_wraps_model_in_normalize_root() {
    let n = norm(2.0, Axis::PosZ, Axis::NegY, [1.0, 2.0, 3.0]);
    let before = two_root_model();
    let after = n.apply(before.clone()).expect("valid normalisation");

    assert_eq!(after.nodes.len(), before.nodes.len() + 1, "one node added");
    assert_eq!(after.roots.len(), 1, "single root");
    let r = after.roots[0];
    let root = &after.nodes[r];
    assert_eq!(root.name.as_deref(), Some("normalize"), "root name");
    assert_eq!(root.parent, None, "root parent");
    assert_eq!(root.children, vec![0, 1], "root children are the old roots");
    assert!(root.meshes.is_empty(), "root has no meshes");
    let expected_root = n.root_transform().expect("valid normalisation");
    assert_mat4_near(
        root.local.to_mat4(),
        expected_root.to_mat4(),
        EPS,
        "root local",
    );

    // The old nodes keep their indices and data; only the old roots gain a parent.
    for (i, old) in before.nodes.iter().enumerate() {
        let new = &after.nodes[i];
        assert_eq!(new.name, old.name, "node {i} name");
        assert_eq!(new.children, old.children, "node {i} children");
        assert_eq!(new.meshes, old.meshes, "node {i} meshes");
        assert_eq!(new.local, old.local, "node {i} local");
        let expected_parent = if before.roots.contains(&i) {
            Some(r)
        } else {
            old.parent
        };
        assert_eq!(new.parent, expected_parent, "node {i} parent");
    }
    assert_eq!(after.meshes.len(), before.meshes.len(), "mesh count");
    assert_eq!(
        after.meshes[0].positions(),
        before.meshes[0].positions(),
        "mesh positions unchanged"
    );
    assert_eq!(after.warnings, before.warnings, "warnings unchanged");

    let b = after.bounds().expect("model has a mesh");
    assert_vec3_near(b.min, Vec3::new(1.0, 2.0, 3.0), 1e-5, "bounds min");
    assert_vec3_near(b.max, Vec3::new(3.0, 4.0, 3.0), 1e-5, "bounds max");
}

// AC5 / Scope: `apply` with parallel axes fails with InvalidNormalization.
#[test]
fn apply_rejects_invalid_normalization() {
    let result = norm(1.0, Axis::PosZ, Axis::NegZ, [0.0; 3]).apply(two_root_model());
    assert!(
        matches!(result, Err(CatalogError::InvalidNormalization { .. })),
        "expected InvalidNormalization, got {result:?}"
    );
}
