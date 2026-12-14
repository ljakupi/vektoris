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

// ---------------------------------------------------------------------------
// Issue #65: per-axis shear check and normalised rotation in `from_mat4`.
// ---------------------------------------------------------------------------

/// Builds an affine matrix from three 3×3 columns and a zero translation.
fn affine_from_cols(x: Vec3, y: Vec3, z: Vec3) -> Mat4 {
    Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), Vec4::W)
}

// AC1 + AC2: a shear in the column with the smallest scale is rejected, whatever the
// position of that column. Each small column (length 0.01) leans towards the 100-scale
// axis by half its length (0.005), so the normalised dot product of the two columns is
// 0.5 / sqrt(1.25) ≈ 0.447, far above the 1e-4 shear tolerance.
#[test]
fn from_mat4_rejects_shear_on_small_scale_axis() {
    let cases = [
        // AC1: scales (100, 0.01, 1), y column sheared towards +X.
        (
            "AC1 scales (100, 0.01, 1)",
            affine_from_cols(
                Vec3::new(100.0, 0.0, 0.0),
                Vec3::new(0.005, 0.01, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ),
        ),
        // AC2: scales (0.01, 100, 1), x column sheared towards +Y.
        (
            "AC2 scales (0.01, 100, 1)",
            affine_from_cols(
                Vec3::new(0.01, 0.005, 0.0),
                Vec3::new(0.0, 100.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ),
        ),
        // AC2: scales (1, 100, 0.01), z column sheared towards +Y.
        (
            "AC2 scales (1, 100, 0.01)",
            affine_from_cols(
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 100.0, 0.0),
                Vec3::new(0.0, 0.005, 0.01),
            ),
        ),
        // AC2: scales (1, 0.01, 100), y column sheared towards the 100-scale z axis,
        // then the whole basis rotated; a rotation must not hide the shear.
        ("AC2 scales (1, 0.01, 100), rotated", {
            let r = Mat4::from_quat(Quat::from_axis_angle(
                Vec3::new(1.0, 2.0, 3.0).normalize(),
                0.7,
            ));
            r * affine_from_cols(
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 0.01, 0.005),
                Vec3::new(0.0, 0.0, 100.0),
            )
        }),
        // AC1 + AC2: the same three scale layouts, with the 0.01 column leaning by 2 % of
        // its length (0.0002) towards the 1-scale axis instead. Normalised dot product
        // 0.02 / sqrt(1.0004) ≈ 0.019996, still 200 × the 1e-4 shear tolerance. A shear
        // towards the 1-scale axis only tilts the 1-scale column, so a recompose check
        // with an absolute tolerance of 1e-4 · (1 + 100) ≈ 0.01 does not see it.
        (
            "AC1 scales (100, 0.01, 1), y leans towards z",
            affine_from_cols(
                Vec3::new(100.0, 0.0, 0.0),
                Vec3::new(0.0, 0.01, 0.0002),
                Vec3::new(0.0, 0.0, 1.0),
            ),
        ),
        (
            "AC2 scales (0.01, 100, 1), x leans towards z",
            affine_from_cols(
                Vec3::new(0.01, 0.0, 0.0002),
                Vec3::new(0.0, 100.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ),
        ),
        (
            "AC2 scales (1, 100, 0.01), z leans towards x",
            affine_from_cols(
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 100.0, 0.0),
                Vec3::new(0.0002, 0.0, 0.01),
            ),
        ),
    ];
    let accepted: Vec<String> = cases
        .iter()
        .filter_map(|(name, m)| {
            Transform::from_mat4(*m).map(|t| format!("{name}: accepted as {t:?}"))
        })
        .collect();
    assert!(
        accepted.is_empty(),
        "sheared matrices must return None:\n{}",
        accepted.join("\n")
    );
}

/// Fixed noise patterns in [-1, 1] (column-major: `pattern[col][row]`). Deterministic,
/// no RNG.
const NOISE_PATTERNS: [[[f32; 3]; 3]; 3] = [
    [[0.7, -1.0, 0.3], [-0.4, 0.9, -0.8], [1.0, -0.6, 0.5]],
    [[-1.0, -1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, 1.0]],
    [[0.2, 0.5, -0.9], [-0.7, -0.1, 0.6], [0.8, -0.3, -1.0]],
];

/// Returns `m` with each 3×3 element of column `i` perturbed by at most
/// `1e-6 · |column i|`, following `pattern`.
fn add_noise(m: Mat4, pattern: &[[f32; 3]; 3]) -> Mat4 {
    let mut cols = [m.x_axis, m.y_axis, m.z_axis];
    for (col, row_noise) in cols.iter_mut().zip(pattern.iter()) {
        let len = col.truncate().length();
        let noise = Vec3::from_array(*row_noise) * (1e-6 * len);
        *col += noise.extend(0.0);
    }
    Mat4::from_cols(cols[0], cols[1], cols[2], m.w_axis)
}

/// The noisy inputs of criteria 3 and 4: every sample transform from #1 with every
/// noise pattern, together with the maximum scale of the sample.
fn noisy_samples() -> Vec<(Mat4, f32)> {
    sample_transforms()
        .into_iter()
        .flat_map(|t| {
            NOISE_PATTERNS
                .iter()
                .map(move |p| (add_noise(t.to_mat4(), p), t.scale.max_element()))
        })
        .collect()
}

// AC3 (regression guard, may pass at RED): nearly orthogonal input is accepted and the
// recomposed matrix matches within 1e-5 · (1 + max scale).
#[test]
fn from_mat4_accepts_near_orthogonal_noise() {
    for (m, max_scale) in noisy_samples() {
        let d = Transform::from_mat4(m)
            .unwrap_or_else(|| panic!("near-orthogonal matrix rejected: {m:?}"));
        assert_mat_near(d.to_mat4(), m, 1e-5 * (1.0 + max_scale));
    }
}

// AC4 (regression guard, may pass at RED): the returned rotation is a unit quaternion
// for the noisy inputs of criterion 3.
#[test]
fn from_mat4_rotation_is_normalised() {
    for (m, _) in noisy_samples() {
        let d = Transform::from_mat4(m)
            .unwrap_or_else(|| panic!("near-orthogonal matrix rejected: {m:?}"));
        let len = d.rotation.length();
        assert!(
            (len - 1.0).abs() <= 1e-6,
            "rotation must be unit: |q| = {len}, q = {:?}, input {m:?}",
            d.rotation
        );
    }
}

// AC5 (regression guard, may pass at RED): a non-affine matrix (bottom row not
// (0, 0, 0, 1)) is rejected.
#[test]
fn from_mat4_rejects_non_affine() {
    let mut m = Mat4::IDENTITY;
    m.x_axis.w = 0.1;
    assert_eq!(Transform::from_mat4(m), None, "x_axis.w = 0.1");

    let mut m = Mat4::IDENTITY;
    m.w_axis.w = 2.0;
    assert_eq!(Transform::from_mat4(m), None, "w_axis.w = 2.0");
}
