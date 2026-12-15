//! Shot header and output settings.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::camera::CameraSpec;
use crate::lighting::LightingSpec;
use crate::set::{CastEntry, SetEntry};

/// One shot: a fixed-length piece of animation rendered from a single shot file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    /// Version of the shot file format. Optional; default 1.
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    /// Shot ID, snake_case (for example `kitchen_intro`). Required.
    pub shot: String,
    /// Length of the shot in seconds. Required.
    pub duration_s: f64,
    /// Frames per second (integer). Required.
    pub fps: u32,
    /// Output image size. Optional; default 1280×720 pixels.
    #[serde(default)]
    pub output: Output,
    /// Static scene elements: catalog props, primitives and generators. Optional; default empty.
    #[serde(default)]
    pub set: Vec<SetEntry>,
    /// Characters and other actors. Optional; default empty.
    #[serde(default)]
    pub cast: Vec<CastEntry>,
    /// The camera. Required.
    pub camera: CameraSpec,
    /// IDs of set or cast objects that must be fully visible in the camera view and not
    /// hidden behind other objects. Optional; default empty.
    #[serde(default)]
    pub require_in_frame: Vec<String>,
    /// Lights. Optional; omitted means the default rig.
    pub lighting: Option<LightingSpec>,
    /// Background colour `"#rrggbb"` (sRGB). Optional; default `"#9aa4ad"`.
    pub background: Option<String>,
}

/// Output image size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Output {
    /// Image width in pixels. Default 1280.
    pub width_px: u32,
    /// Image height in pixels. Default 720.
    pub height_px: u32,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            width_px: 1280,
            height_px: 720,
        }
    }
}

fn default_format_version() -> u32 {
    1
}
