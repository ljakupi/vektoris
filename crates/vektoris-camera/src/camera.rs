//! Static camera: position, orientation, lens, view/projection and point projection.

use crate::lens::Lens;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Quat, Vec2, Vec3};

/// Errors from lens validation and camera construction.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CameraError {
    /// A lens value is zero, negative, non-finite, or `near_m >= far_m`.
    #[error("invalid lens: {reason}")]
    InvalidLens {
        /// Which value is wrong and why.
        reason: &'static str,
    },
    /// The look-at target coincides with the camera position (no view direction).
    #[error("degenerate look-at: target equals camera position")]
    DegenerateLookAt,
    /// The output aspect ratio (width / height) is not finite and positive.
    #[error("invalid aspect ratio {aspect}")]
    InvalidAspect {
        /// The rejected aspect ratio.
        aspect: f32,
    },
}

/// A static camera: world position, orientation and lens. Looks down local −Z, local +Y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Camera position in world space, metres.
    pub position: Vec3,
    /// Orientation: rotates camera-local axes into world space.
    pub rotation: Quat,
    /// The lens.
    pub lens: Lens,
}

/// A world point projected into an image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    /// Pixel coordinates: origin top-left, x right, y down; pixel `(i, j)` covers
    /// `[i, i+1) × [j, j+1)`.
    pub pixel: Vec2,
    /// Distance in front of the camera along the view direction, metres.
    pub depth_m: f32,
}

impl Camera {
    /// A camera at `position` looking at `target`.
    ///
    /// Up hint +Y; if the view direction is within 0.1° of ±Y, the up hint is −Z
    /// (so a top-down view has −Z at the top of the image).
    ///
    /// # Errors
    /// [`CameraError::DegenerateLookAt`] if `target == position`.
    pub fn look_at(position: Vec3, target: Vec3, lens: Lens) -> Result<Self, CameraError> {
        let _ = (position, target, lens);
        todo!()
    }

    /// View direction: local −Z in world space.
    pub fn forward(&self) -> Vec3 {
        todo!()
    }

    /// World → view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        todo!()
    }

    /// Right-handed perspective projection with depth range 0..1 (wgpu convention).
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let _ = aspect;
        todo!()
    }

    /// Projects a world point to pixel coordinates (origin top-left, x right, y down;
    /// pixel `(i, j)` covers `[i, i+1) × [j, j+1)`) and view depth.
    ///
    /// Returns `None` if the point is behind the camera (view depth <= 0).
    pub fn project(&self, point: Vec3, width_px: u32, height_px: u32) -> Option<Projection> {
        let _ = (point, width_px, height_px);
        todo!()
    }

    /// A camera on the ray from `bounds.center()` along `direction`, looking at the centre,
    /// at the distance where the bounding sphere fits both fields of view times `margin`
    /// (>= 1).
    ///
    /// # Errors
    /// [`CameraError::InvalidAspect`] for a non-positive or non-finite aspect;
    /// [`CameraError::DegenerateLookAt`] for a zero direction.
    pub fn fit_to_bounds(
        bounds: &Aabb,
        direction: Vec3,
        lens: Lens,
        aspect: f32,
        margin: f32,
    ) -> Result<Self, CameraError> {
        let _ = (bounds, direction, lens, aspect, margin);
        todo!()
    }
}

#[cfg(test)]
mod tests;
