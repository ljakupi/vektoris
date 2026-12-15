//! Ambient and directional lights.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// Lighting of a shot. Omitted lighting means the default rig (ambient 0.25 grey and one
/// white directional key light, intensity 0.8, travelling along `[-0.4, -1.0, -0.3]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LightingSpec {
    /// Ambient light. Optional.
    pub ambient: Option<AmbientSpec>,
    /// Lights, tagged by `type`. Default empty.
    #[serde(default)]
    pub lights: Vec<LightSpec>,
}

/// Uniform ambient light.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AmbientSpec {
    /// Colour `"#rrggbb"` (sRGB). Required.
    pub color: String,
    /// Intensity multiplier (unitless). Required.
    pub intensity: f32,
}

/// A light source, tagged by `type`.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LightSpec {
    /// A directional light (like the sun).
    Directional {
        /// Direction the light travels `[x, y, z]`; need not be normalised. Required.
        direction: [f32; 3],
        /// Colour `"#rrggbb"` (sRGB). Default `"#ffffff"`.
        color: String,
        /// Intensity multiplier (unitless). Required.
        intensity: f32,
    },
}

impl<'de> Deserialize<'de> for LightSpec {
    fn deserialize<D: Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        todo!("#12: deserialize LightSpec (internally tagged by `type`)")
    }
}
