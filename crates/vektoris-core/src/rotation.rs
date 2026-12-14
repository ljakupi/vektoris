//! Rotation helpers implementing the shot-file conventions (see `docs/conventions.md`).
//!
//! Right-handed, Y up. All rotations are unit quaternions internally.

use glam::Quat;

/// Rotation about +Y in degrees, counter-clockwise seen from above (right-hand rule).
///
/// `yaw_deg(90.0)` maps +Z to +X.
pub fn yaw_deg(yaw_deg: f32) -> Quat {
    let _ = yaw_deg;
    todo!()
}

/// Intrinsic Euler angles in degrees, applied X, then Y (new), then Z (newest):
/// `R = Rx · Ry · Rz`.
pub fn euler_xyz_deg(rotation_deg: [f32; 3]) -> Quat {
    let _ = rotation_deg;
    todo!()
}

#[cfg(test)]
mod tests;
