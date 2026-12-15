//! Scene lights: an ambient term plus directional lights (see `docs/conventions.md`).

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;

/// A light infinitely far away, shining uniformly along one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLight {
    /// Direction the light travels (from the light towards the scene), normalised.
    pub direction: Vec3,
    /// Light colour (linear).
    pub color: LinearRgb,
    /// Intensity multiplier applied to `color`.
    pub intensity: f32,
}

/// The lights of a scene: one ambient term and any number of directional lights.
#[derive(Debug, Clone, PartialEq)]
pub struct Lights {
    /// Ambient light colour (linear), added uniformly to every surface.
    pub ambient: LinearRgb,
    /// Directional lights, in order.
    pub directional: Vec<DirectionalLight>,
}

impl Default for Lights {
    /// The default rig: ambient `(0.25, 0.25, 0.25)` and one white key light with
    /// intensity 0.8 travelling along `normalize(-0.4, -1.0, -0.3)`.
    fn default() -> Self {
        Self {
            ambient: LinearRgb {
                r: 0.25,
                g: 0.25,
                b: 0.25,
            },
            directional: vec![DirectionalLight {
                direction: Vec3::new(-0.4, -1.0, -0.3).normalize(),
                color: LinearRgb {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                },
                intensity: 0.8,
            }],
        }
    }
}

#[cfg(test)]
mod tests;
