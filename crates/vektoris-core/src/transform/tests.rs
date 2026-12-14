//! Tests for `Transform` (issue #1, criteria 4 to 7).

use super::Transform;
use glam::{Mat4, Quat, Vec3, Vec4};

fn assert_vec_near(actual: Vec3, expected: Vec3, eps: f32) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "expected {expected:?}, got {actual:?} (eps {eps})"
    );
}

fn assert_mat_near(actual: Mat4, expected: Mat4, eps: f32) {
    let (a, e) = (actual.to_cols_array(), expected.to_cols_array());
    for (i, (x, y)) in a.iter().zip(e.iter()).enumerate() {
        assert!(
            (x - y).abs() <= eps,
            "element {i}: expected {y}, got {x}\nexpected {expected:?}\ngot {actual:?}"
        );
    }
}

/// Transforms with non-uniform positive scale and assorted rotations.
fn sample_transforms() -> Vec<Transform> {
    vec![
        Transform::new(
            Vec3::new(1.0, 2.0, 3.0),
            Quat::IDENTITY,
            Vec3::new(2.0, 1.0, 0.5),
        ),
        Transform::new(
            Vec3::new(-4.0, 0.0, 2.5),
            Quat::from_rotation_y(90_f32.to_radians()),
            Vec3::new(2.0, 1.0, 1.0),
        ),
        Transform::new(
            Vec3::new(0.25, -1.5, 10.0),
            Quat::from_euler(
                glam::EulerRot::XYZ,
                30_f32.to_radians(),
                -50_f32.to_radians(),
                120_f32.to_radians(),
            ),
            Vec3::new(0.1, 3.0, 1.7),
        ),
        Transform::new(
            Vec3::ZERO,
            Quat::from_axis_angle(Vec3::new(1.0, 1.0, 1.0).normalize(), 2.0),
            Vec3::new(1.0, 0.25, 4.0),
        ),
    ]
}

// AC4: to_mat4 equals Mat4::from_scale_rotation_translation(scale, rotation, translation).
#[test]
fn to_mat4_matches_glam_srt() {
    for t in sample_transforms() {
        let expected = Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.translation);
        assert_mat_near(t.to_mat4(), expected, 1e-6);
    }
}

// AC4: transform_point agrees with the matrix.
#[test]
fn transform_point_agrees_with_matrix() {
    let points = [
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(1.0, -2.0, 0.5),
        Vec3::new(-3.0, 4.0, 7.0),
    ];
    for t in sample_transforms() {
        let m = Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.translation);
        for p in points {
            assert_vec_near(t.transform_point(p), m.transform_point3(p), 1e-5);
        }
    }
}

// AC4: hand-computed T·R·S order. Scale (2,1,1) takes (1,0,0) to (2,0,0); a 90 degree
// rotation about +Y takes +X to -Z, giving (0,0,-2); translation (1,2,3) gives (1,2,1).
#[test]
fn transform_point_applies_scale_then_rotation_then_translation() {
    let t = Transform::new(
        Vec3::new(1.0, 2.0, 3.0),
        Quat::from_rotation_y(90_f32.to_radians()),
        Vec3::new(2.0, 1.0, 1.0),
    );
    assert_vec_near(t.transform_point(Vec3::X), Vec3::new(1.0, 2.0, 1.0), 1e-5);
    // Column 3 of the matrix is the translation.
    let m = t.to_mat4();
    assert_vec_near(m.w_axis.truncate(), Vec3::new(1.0, 2.0, 3.0), 1e-6);
}

// AC4 (supporting): constructors store their arguments.
#[test]
fn constructors_store_fields() {
    let tr = Vec3::new(1.0, 2.0, 3.0);
    let rot = Quat::from_rotation_x(0.5);
    let sc = Vec3::new(2.0, 3.0, 4.0);
    let t = Transform::new(tr, rot, sc);
    assert_eq!((t.translation, t.rotation, t.scale), (tr, rot, sc));
    let t = Transform::from_translation(tr);
    assert_eq!(
        (t.translation, t.rotation, t.scale),
        (tr, Quat::IDENTITY, Vec3::ONE)
    );
    assert_vec_near(
        t.transform_point(Vec3::new(1.0, 1.0, 1.0)),
        Vec3::new(2.0, 3.0, 4.0),
        1e-6,
    );
}

// AC5: from_mat4(t.to_mat4()) round-trips for non-uniform positive scale.
#[test]
fn from_mat4_round_trips() {
    for t in sample_transforms() {
        let m = t.to_mat4();
        let d = Transform::from_mat4(m).expect("decomposable affine matrix");
        assert_mat_near(d.to_mat4(), m, 1e-5);
        assert_vec_near(d.translation, t.translation, 1e-5);
        assert_vec_near(d.scale, t.scale, 1e-5);
        assert!(
            d.rotation.is_normalized(),
            "rotation must be unit: {:?}",
            d.rotation
        );
    }
}

// AC6: shear is rejected.
#[test]
fn from_mat4_rejects_shear() {
    // y axis leans towards +X: the basis is not orthogonal.
    let m = Mat4::from_cols(
        Vec4::new(1.0, 0.0, 0.0, 0.0),
        Vec4::new(0.5, 1.0, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0, 0.0),
        Vec4::new(0.0, 0.0, 0.0, 1.0),
    );
    assert_eq!(Transform::from_mat4(m), None);
}

// AC6: zero scale on one axis is rejected.
#[test]
fn from_mat4_rejects_zero_scale() {
    let m = Mat4::from_scale(Vec3::new(1.0, 0.0, 1.0));
    assert_eq!(Transform::from_mat4(m), None);
}

// AC6: NaN anywhere is rejected.
#[test]
fn from_mat4_rejects_nan() {
    let m = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    assert_eq!(Transform::from_mat4(m), None);
    let m = Mat4::from_scale(Vec3::new(1.0, f32::NAN, 1.0));
    assert_eq!(Transform::from_mat4(m), None);
}

// AC6 / interface sketch: a negative determinant (mirror) is rejected.
#[test]
fn from_mat4_rejects_negative_determinant() {
    let m = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    assert_eq!(Transform::from_mat4(m), None);
}

// AC7: Default equals IDENTITY, and IDENTITY has the expected parts.
#[test]
fn default_is_identity() {
    assert_eq!(Transform::default(), Transform::IDENTITY);
    assert_eq!(Transform::IDENTITY.translation, Vec3::ZERO);
    assert_eq!(Transform::IDENTITY.rotation, Quat::IDENTITY);
    assert_eq!(Transform::IDENTITY.scale, Vec3::ONE);
}

// AC7: the identity transform leaves points unchanged.
#[test]
fn identity_leaves_points_unchanged() {
    for p in [
        Vec3::ZERO,
        Vec3::new(1.0, -2.0, 3.5),
        Vec3::new(-100.0, 0.25, 7.0),
    ] {
        assert_eq!(Transform::IDENTITY.transform_point(p), p);
    }
    assert_mat_near(Transform::IDENTITY.to_mat4(), Mat4::IDENTITY, 0.0);
}
