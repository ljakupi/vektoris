//! Orthographic camera with top-down plan and side elevation framing.

use crate::camera::{CameraError, Projection};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Quat, Vec3};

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
    /// aspect `w / h`, with `margin` (>= 1; smaller values are treated as 1).
    ///
    /// # Errors
    /// [`CameraError::InvalidAspect`] for a non-finite or non-positive aspect;
    /// [`CameraError::DegenerateLookAt`] for bounds with a non-finite component.
    pub fn plan(bounds: &Aabb, aspect: f32, margin: f32) -> Result<Self, CameraError> {
        let _ = (bounds, aspect, margin);
        todo!("issue #32: OrthoCamera::plan")
    }

    /// A side elevation of `bounds` seen from +X (image right = −Z, image up = +Y) for an
    /// output aspect `w / h`, with `margin` (>= 1; smaller values are treated as 1).
    ///
    /// # Errors
    /// [`CameraError::InvalidAspect`] for a non-finite or non-positive aspect;
    /// [`CameraError::DegenerateLookAt`] for bounds with a non-finite component.
    pub fn elevation(bounds: &Aabb, aspect: f32, margin: f32) -> Result<Self, CameraError> {
        let _ = (bounds, aspect, margin);
        todo!("issue #32: OrthoCamera::elevation")
    }

    /// View direction: local −Z in world space.
    pub fn forward(&self) -> Vec3 {
        todo!("issue #32: OrthoCamera::forward")
    }

    /// World → view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        todo!("issue #32: OrthoCamera::view_matrix")
    }

    /// Right-handed orthographic projection with depth range 0..1 (wgpu convention).
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let _ = aspect;
        todo!("issue #32: OrthoCamera::projection_matrix")
    }

    /// Projects a world point to pixel coordinates (origin top-left, x right, y down;
    /// pixel `(i, j)` covers `[i, i+1) × [j, j+1)`) and view depth.
    ///
    /// Returns `None` if the view depth is <= 0.
    pub fn project(&self, point: Vec3, width_px: u32, height_px: u32) -> Option<Projection> {
        let _ = (point, width_px, height_px);
        todo!("issue #32: OrthoCamera::project")
    }
}
