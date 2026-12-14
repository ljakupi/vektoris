//! Tests for the rotation conventions (issue #1, criteria 2 and 3).
//!
//! Expected vectors are hand-computed from the right-handed, Y-up convention:
//! Rx(90) maps +Y to +Z and +Z to -Y; Ry(90) maps +Z to +X and +X to -Z;
//! Rz(90) maps +X to +Y and +Y to -X.

use super::{euler_xyz_deg, yaw_deg};
use glam::{Mat3, Quat, Vec3};

const EPS: f32 = 1e-6;

fn assert_vec_near(actual: Vec3, expected: Vec3, eps: f32) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "expected {expected:?}, got {actual:?} (eps {eps})"
    );
}

/// Quaternions q and -q are the same rotation, so compare rotation matrices.
fn assert_same_rotation(a: Quat, b: Quat, eps: f32) {
    let (ma, mb) = (Mat3::from_quat(a), Mat3::from_quat(b));
    for (ca, cb) in [
        (ma.x_axis, mb.x_axis),
        (ma.y_axis, mb.y_axis),
        (ma.z_axis, mb.z_axis),
    ] {
        assert_vec_near(ca, cb, eps);
    }
}

// AC2: yaw_deg(90) rotates +Z to +X.
#[test]
fn yaw_90_maps_plus_z_to_plus_x() {
    let q = yaw_deg(90.0);
    assert!(q.is_normalized(), "yaw quaternion must be unit: {q:?}");
    assert_vec_near(q * Vec3::Z, Vec3::X, EPS);
    // Counter-clockwise from above: +X continues on to -Z; +Y is the axis.
    assert_vec_near(q * Vec3::X, Vec3::NEG_Z, EPS);
    assert_vec_near(q * Vec3::Y, Vec3::Y, EPS);
}

// AC2: yaw_deg(-90) rotates +Z to -X.
#[test]
fn yaw_minus_90_maps_plus_z_to_minus_x() {
    let q = yaw_deg(-90.0);
    assert_vec_near(q * Vec3::Z, Vec3::NEG_X, EPS);
    assert_vec_near(q * Vec3::X, Vec3::Z, EPS);
}

// AC2 (supporting): yaw_deg(0) is the identity and yaw_deg(180) turns +Z to -Z.
#[test]
fn yaw_zero_and_half_turn() {
    assert_vec_near(yaw_deg(0.0) * Vec3::Z, Vec3::Z, EPS);
    assert_vec_near(yaw_deg(0.0) * Vec3::X, Vec3::X, EPS);
    assert_vec_near(yaw_deg(180.0) * Vec3::Z, Vec3::NEG_Z, EPS);
    assert_vec_near(yaw_deg(180.0) * Vec3::X, Vec3::NEG_X, EPS);
}

// AC3: intrinsic X-then-Y: [90, 90, 0] maps +Z to +X (extrinsic would give -Y).
#[test]
fn euler_90_90_0_is_intrinsic() {
    let q = euler_xyz_deg([90.0, 90.0, 0.0]);
    assert!(q.is_normalized(), "euler quaternion must be unit: {q:?}");
    assert_vec_near(q * Vec3::Z, Vec3::X, EPS);
}

// AC3: intrinsic Y-then-Z: [0, 90, 90] maps +X to +Y (Rz first gives +Y, Ry keeps it);
// the extrinsic order Rz·Ry would give -Z.
#[test]
fn euler_0_90_90_is_intrinsic() {
    let q = euler_xyz_deg([0.0, 90.0, 90.0]);
    assert_vec_near(q * Vec3::X, Vec3::Y, EPS);
}

// AC3 (supporting): single-axis Euler angles follow the right-hand rule.
#[test]
fn euler_single_axes_follow_right_hand_rule() {
    assert_vec_near(euler_xyz_deg([90.0, 0.0, 0.0]) * Vec3::Y, Vec3::Z, EPS);
    assert_vec_near(euler_xyz_deg([0.0, 0.0, 90.0]) * Vec3::X, Vec3::Y, EPS);
    assert_vec_near(euler_xyz_deg([0.0, 0.0, 0.0]) * Vec3::Z, Vec3::Z, EPS);
}

// AC3: euler_xyz_deg([0, a, 0]) equals yaw_deg(a) for several angles.
#[test]
fn euler_pure_y_equals_yaw() {
    for a in [
        -270.0, -135.0, -90.0, -30.0, 0.0, 17.5, 45.0, 90.0, 180.0, 359.0,
    ] {
        assert_same_rotation(euler_xyz_deg([0.0, a, 0.0]), yaw_deg(a), EPS);
    }
}

// AC3 (supporting): a non-axis-aligned case against the hand-built product Rx·Ry·Rz.
#[test]
fn euler_general_matches_rx_ry_rz_product() {
    let (x, y, z) = (30.0_f32, -50.0_f32, 120.0_f32);
    let expected = Mat3::from_rotation_x(x.to_radians())
        * Mat3::from_rotation_y(y.to_radians())
        * Mat3::from_rotation_z(z.to_radians());
    let q = euler_xyz_deg([x, y, z]);
    let m = Mat3::from_quat(q);
    for (ca, cb) in [
        (m.x_axis, expected.x_axis),
        (m.y_axis, expected.y_axis),
        (m.z_axis, expected.z_axis),
    ] {
        assert_vec_near(ca, cb, 1e-5);
    }
}
