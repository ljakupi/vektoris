//! Orthographic camera with top-down plan and side elevation framing.

use crate::camera::{CameraError, Projection};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat3, Mat4, Quat, Vec2, Vec3};

/// Smallest half height of a framed orthographic view, metres.
pub const MIN_HALF_HEIGHT_M: f32 = 0.5;

/// An orthographic camera: looks down local −Z, local +Y up in the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthoCamera {
    /// Camera position in world space, metres.
    pub position: Vec3,
    /// Orientation: rotates camera-local axes into world space.
    pub rotation: Quat,
    /// Half of the visible height in metres; the half width is `half_height_m · aspect`.
    pub half_height_m: f32,
    /// Near clip plane distance in metres.
    pub near_m: f32,
    /// Far clip plane distance in metres.
    pub far_m: f32,
}

impl OrthoCamera {
    /// A top-down plan view of `bounds` (image right = +X, image up = −Z) for an output
    /// aspect `w / h`, with `margin` (>= 1; smaller or non-finite values are treated as 1).
    ///
    /// # Errors
    /// [`CameraError::InvalidAspect`] for a non-finite or non-positive aspect;
    /// [`CameraError::DegenerateLookAt`] for bounds with a non-finite component.
    pub fn plan(bounds: &Aabb, aspect: f32, margin: f32) -> Result<Self, CameraError> {
        let (centre, size) = checked(bounds, aspect)?;
        Ok(Self {
            position: Vec3::new(centre.x, bounds.max.y + 1.0, centre.z),
            rotation: basis(Vec3::X, Vec3::NEG_Z, Vec3::Y),
            half_height_m: half_height(size.z, size.x, aspect, margin),
            near_m: 0.5,
            far_m: size.y + 1.5,
        })
    }

    /// A side elevation of `bounds` seen from +X (image right = −Z, image up = +Y) for an
    /// output aspect `w / h`, with `margin` (>= 1; smaller or non-finite values are treated as 1).
    ///
    /// # Errors
    /// [`CameraError::InvalidAspect`] for a non-finite or non-positive aspect;
    /// [`CameraError::DegenerateLookAt`] for bounds with a non-finite component.
    pub fn elevation(bounds: &Aabb, aspect: f32, margin: f32) -> Result<Self, CameraError> {
        let (centre, size) = checked(bounds, aspect)?;
        Ok(Self {
            position: Vec3::new(bounds.max.x + 1.0, centre.y, centre.z),
            rotation: basis(Vec3::NEG_Z, Vec3::Y, Vec3::X),
            half_height_m: half_height(size.y, size.z, aspect, margin),
            near_m: 0.5,
            far_m: size.x + 1.5,
        })
    }

    /// View direction: local −Z in world space.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// World → view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position).inverse()
    }

    /// Right-handed orthographic projection with depth range 0..1 (wgpu convention).
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let half_width = self.half_height_m * aspect;
        vektoris_core::glam::camera::rh::proj::directx::orthographic(
            -half_width,
            half_width,
            -self.half_height_m,
            self.half_height_m,
            self.near_m,
            self.far_m,
        )
    }

    /// Projects a world point to pixel coordinates (origin top-left, x right, y down;
    /// pixel `(i, j)` covers `[i, i+1) × [j, j+1)`) and view depth.
    ///
    /// Returns `None` if the view depth is <= 0.
    pub fn project(&self, point: Vec3, width_px: u32, height_px: u32) -> Option<Projection> {
        let view = self.rotation.inverse() * (point - self.position);
        let depth_m = -view.z;
        if depth_m <= 0.0 || depth_m.is_nan() {
            return None;
        }
        let (w, h) = (width_px as f32, height_px as f32);
        let ndc_x = view.x / (self.half_height_m * (w / h));
        let ndc_y = view.y / self.half_height_m;
        Some(Projection {
            pixel: Vec2::new((1.0 + ndc_x) * 0.5 * w, (1.0 - ndc_y) * 0.5 * h),
            depth_m,
        })
    }
}

/// Validates aspect and bounds; returns the bounds centre and size.
fn checked(bounds: &Aabb, aspect: f32) -> Result<(Vec3, Vec3), CameraError> {
    if !aspect.is_finite() || aspect <= 0.0 {
        return Err(CameraError::InvalidAspect { aspect });
    }
    if !bounds.min.is_finite() || !bounds.max.is_finite() {
        return Err(CameraError::DegenerateLookAt);
    }
    Ok((bounds.center(), bounds.size()))
}

/// Half height fitting `vertical` metres of height and `horizontal` metres of width.
fn half_height(vertical: f32, horizontal: f32, aspect: f32, margin: f32) -> f32 {
    let fit = (vertical / 2.0).max(horizontal / (2.0 * aspect));
    (fit * if margin.is_finite() {
        margin.max(1.0)
    } else {
        1.0
    })
    .max(MIN_HALF_HEIGHT_M)
}

/// Rotation from explicit basis columns `(right, up, back)`.
fn basis(right: Vec3, up: Vec3, back: Vec3) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(right, up, back)).normalize()
}
