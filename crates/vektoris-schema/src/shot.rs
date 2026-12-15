//! Shot header and output settings.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
        todo!("#11: default output 1280×720")
    }
}

fn default_format_version() -> u32 {
    todo!("#11: default format_version 1")
}
