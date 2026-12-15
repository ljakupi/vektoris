//! Shot lighting: [`Lights`] from a [`LightingSpec`].

use vektoris_schema::LightingSpec;

use crate::lights::Lights;

/// Converts the shot's lighting: omitted lighting gives [`Lights::default()`]; otherwise
/// the ambient term is its linear colour times its intensity (black when `ambient` is
/// omitted), and every directional light keeps its normalised direction, linear colour
/// and intensity, in order.
pub fn lights_from_spec(spec: Option<&LightingSpec>) -> Lights {
    let _ = spec;
    todo!("#22: lights from the shot's lighting spec")
}
