//! Physical lens model with horizontal sensor fit (see `docs/conventions.md`, "Camera").

use crate::camera::CameraError;

/// A physical lens: focal length, sensor size and clip planes.
///
/// The sensor fit is horizontal: the horizontal field of view follows from the sensor
/// width, the vertical one from the output aspect ratio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lens {
    /// Focal length in millimetres.
    pub focal_length_mm: f32,
    /// Sensor size `[width, height]` in millimetres.
    pub sensor_mm: [f32; 2],
    /// Near clip plane distance in metres.
    pub near_m: f32,
    /// Far clip plane distance in metres.
    pub far_m: f32,
}

impl Default for Lens {
    /// 35 mm lens, full-frame sensor `[36, 24]`, near 0.05 m, far 500 m.
    fn default() -> Self {
        todo!()
    }
}

impl Lens {
    /// Checks that all values are finite and positive and that `near_m < far_m`.
    ///
    /// # Errors
    /// [`CameraError::InvalidLens`] naming the offending value.
    pub fn validate(&self) -> Result<(), CameraError> {
        todo!()
    }

    /// Horizontal field of view in radians: `2·atan(sensor_w / (2·f))`.
    pub fn horizontal_fov_rad(&self) -> f32 {
        todo!()
    }

    /// Vertical field of view in radians for an output of `aspect = width / height`:
    /// `2·atan(tan(hfov/2) / aspect)`.
    pub fn vertical_fov_rad(&self, aspect: f32) -> f32 {
        let _ = aspect;
        todo!()
    }
}

#[cfg(test)]
mod tests;
