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
        Self {
            focal_length_mm: 35.0,
            sensor_mm: [36.0, 24.0],
            near_m: 0.05,
            far_m: 500.0,
        }
    }
}

/// True for finite values strictly greater than zero.
fn positive(x: f32) -> bool {
    x.is_finite() && x > 0.0
}

impl Lens {
    /// Checks that all values are finite and positive and that `near_m < far_m`.
    ///
    /// # Errors
    /// [`CameraError::InvalidLens`] naming the offending value.
    pub fn validate(&self) -> Result<(), CameraError> {
        let checks = [
            (
                self.focal_length_mm,
                "focal_length_mm must be finite and > 0",
            ),
            (self.sensor_mm[0], "sensor_mm width must be finite and > 0"),
            (self.sensor_mm[1], "sensor_mm height must be finite and > 0"),
            (self.near_m, "near_m must be finite and > 0"),
            (self.far_m, "far_m must be finite and > 0"),
        ];
        for (value, reason) in checks {
            if !positive(value) {
                return Err(CameraError::InvalidLens { reason });
            }
        }
        if self.near_m >= self.far_m {
            return Err(CameraError::InvalidLens {
                reason: "near_m must be less than far_m",
            });
        }
        Ok(())
    }

    /// `tan(hfov / 2) = sensor_w / (2·f)`.
    pub(crate) fn half_tan_horizontal(&self) -> f32 {
        self.sensor_mm[0] / (2.0 * self.focal_length_mm)
    }

    /// Horizontal field of view in radians: `2·atan(sensor_w / (2·f))`.
    pub fn horizontal_fov_rad(&self) -> f32 {
        2.0 * self.half_tan_horizontal().atan()
    }

    /// Vertical field of view in radians for an output of `aspect = width / height`:
    /// `2·atan(tan(hfov/2) / aspect)`.
    pub fn vertical_fov_rad(&self, aspect: f32) -> f32 {
        2.0 * (self.half_tan_horizontal() / aspect).atan()
    }
}

#[cfg(test)]
mod tests;
