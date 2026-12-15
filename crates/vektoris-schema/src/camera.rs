//! Static camera described like a physical lens.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// A static camera: position, aim and a physical lens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraSpec {
    /// Camera position in metres `[x, y, z]`. Required.
    pub position_m: [f32; 3],
    /// What the camera looks at: a point `[x, y, z]` in metres or an object ID. Required.
    pub look_at: LookAt,
    /// Focal length in millimetres. Default 35.
    #[serde(default = "default_focal_length_mm")]
    pub focal_length_mm: f32,
    /// Sensor size `[width, height]` in millimetres. Default `[36, 24]` (full frame).
    #[serde(default = "default_sensor_mm")]
    pub sensor_mm: [f32; 2],
    /// Near clip plane in metres. Default 0.05.
    #[serde(default = "default_near_m")]
    pub near_m: f32,
    /// Far clip plane in metres. Default 500.
    #[serde(default = "default_far_m")]
    pub far_m: f32,
    /// Aperture as an f-number (recorded, not rendered). Optional.
    pub aperture_f: Option<f32>,
    /// Focus distance in metres (recorded, not rendered). Optional.
    pub focus_distance_m: Option<f32>,
}

/// Camera aim: a point in metres or the ID of an object in the shot.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum LookAt {
    /// A point `[x, y, z]` in metres.
    Point([f32; 3]),
    /// The ID of a set or cast object.
    Object(String),
}

impl<'de> Deserialize<'de> for LookAt {
    fn deserialize<D: Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        todo!("#12: deserialize LookAt (untagged point or object ID)")
    }
}

fn default_focal_length_mm() -> f32 {
    todo!("#12: default focal length")
}

fn default_sensor_mm() -> [f32; 2] {
    todo!("#12: default sensor size")
}

fn default_near_m() -> f32 {
    todo!("#12: default near plane")
}

fn default_far_m() -> f32 {
    todo!("#12: default far plane")
}
