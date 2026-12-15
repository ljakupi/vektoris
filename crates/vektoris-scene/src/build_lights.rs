//! Shot lighting: [`Lights`] from a [`LightingSpec`].

use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::Vec3;
use vektoris_schema::{LightSpec, LightingSpec};

use crate::lights::{DirectionalLight, Lights};

/// Converts the shot's lighting: omitted lighting gives [`Lights::default()`]; otherwise
/// the ambient term is its linear colour times its intensity (black when `ambient` is
/// omitted), and every directional light keeps its normalised direction, linear colour
/// and intensity, in order.
pub fn lights_from_spec(spec: Option<&LightingSpec>) -> Lights {
    let Some(spec) = spec else {
        return Lights::default();
    };
    let ambient = spec.ambient.as_ref().map_or(
        LinearRgb {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        |a| {
            let c = linear(&a.color);
            LinearRgb {
                r: c.r * a.intensity,
                g: c.g * a.intensity,
                b: c.b * a.intensity,
            }
        },
    );
    let directional = spec
        .lights
        .iter()
        .map(|light| match light {
            LightSpec::Directional {
                direction,
                color,
                intensity,
            } => DirectionalLight {
                direction: Vec3::from_array(*direction).normalize_or_zero(),
                color: linear(color),
                intensity: *intensity,
            },
        })
        .collect();
    Lights {
        ambient,
        directional,
    }
}

/// A `"#rrggbb"` colour in linear space; the shot is validated, so it parses.
fn linear(text: &str) -> LinearRgb {
    text.parse::<Srgb8>().map_or(
        LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
        LinearRgb::from,
    )
}
