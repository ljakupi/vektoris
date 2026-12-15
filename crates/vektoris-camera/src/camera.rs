//! Static camera: position, orientation, lens, view/projection and point projection.

use crate::lens::Lens;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat3, Mat4, Quat, Vec2, Vec3};

/// Errors from lens validation and camera construction.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CameraError {
    /// A lens value is zero, negative, non-finite, or `near_m >= far_m`.
    #[error("invalid lens: {reason}")]
    InvalidLens {
        /// Which value is wrong and why.
        reason: &'static str,
    },
    /// No valid view direction: the look-at target coincides with the camera position, or
    /// framing bounds have a non-finite component.
    #[error(
        "degenerate view: no valid view direction (target equals position) or non-finite bounds"
    )]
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
        let forward = (target - position)
            .try_normalize()
            .ok_or(CameraError::DegenerateLookAt)?;
        // cos(0.1°): view directions at least this close to ±Y use the −Z up hint.
        let vertical_cos = 0.1_f32.to_radians().cos();
        let up_hint = if forward.y.abs() >= vertical_cos {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        let right = forward.cross(up_hint).normalize();
        let up = right.cross(forward);
        let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, -forward)).normalize();
        Ok(Self {
            position,
            rotation,
            lens,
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

    /// Right-handed perspective projection with depth range 0..1 (wgpu convention).
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        vektoris_core::glam::camera::rh::proj::directx::perspective(
            self.lens.vertical_fov_rad(aspect),
            aspect,
            self.lens.near_m,
            self.lens.far_m,
        )
    }

    /// Projects a world point to pixel coordinates (origin top-left, x right, y down;
    /// pixel `(i, j)` covers `[i, i+1) × [j, j+1)`) and view depth.
    ///
    /// Returns `None` if the point is behind the camera (view depth <= 0).
    pub fn project(&self, point: Vec3, width_px: u32, height_px: u32) -> Option<Projection> {
        let view = self.rotation.inverse() * (point - self.position);
        let depth_m = -view.z;
        if depth_m <= 0.0 || depth_m.is_nan() {
            return None;
        }
        let (w, h) = (width_px as f32, height_px as f32);
        let tan_half_h = self.lens.half_tan_horizontal();
        let tan_half_v = tan_half_h / (w / h);
        let ndc_x = view.x / (depth_m * tan_half_h);
        let ndc_y = view.y / (depth_m * tan_half_v);
        Some(Projection {
            pixel: Vec2::new((1.0 + ndc_x) * 0.5 * w, (1.0 - ndc_y) * 0.5 * h),
            depth_m,
        })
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
        if !aspect.is_finite() || aspect <= 0.0 {
            return Err(CameraError::InvalidAspect { aspect });
        }
        lens.validate()?;
        let dir = direction
            .try_normalize()
            .ok_or(CameraError::DegenerateLookAt)?;
        let centre = bounds.center();
        let radius = bounds.size().length() * 0.5;
        let half_fov = lens.horizontal_fov_rad().min(lens.vertical_fov_rad(aspect)) * 0.5;
        let distance = margin.max(1.0) * radius / half_fov.sin();
        Self::look_at(centre + dir * distance, centre, lens)
    }
}

#[cfg(test)]
mod tests;
