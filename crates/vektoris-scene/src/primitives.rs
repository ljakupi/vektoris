//! Primitive meshes (box, plane, cylinder, sphere, capsule, wedge, stairs) that follow the
//! asset placement rules: ground point at the origin, facing +Z, sized in metres.

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

/// The kind of a generated primitive mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    /// An axis-aligned box of `size_m` (flat shaded).
    Box,
    /// A horizontal plane at `y = 0`, `x` by `z`; `size_m[1]` must be 0.
    Plane,
    /// A vertical cylinder: diameters `x`/`z` (elliptical if different), height `y`.
    Cylinder,
    /// An ellipsoid with diameters `x`/`y`/`z`.
    Sphere,
    /// A vertical capsule: diameter `x` (= `z`), total height `y` ≥ diameter.
    Capsule,
    /// A wedge (ramp): full height at −Z, zero height at +Z (flat shaded).
    Wedge,
    /// Stairs rising toward −Z with `max(1, round(height / 0.18))` steps (flat shaded).
    Stairs,
}

/// Builds the mesh of a primitive with its ground point at the origin, facing +Z.
///
/// # Errors
/// Returns [`PrimitiveError::InvalidSize`] if `size_m` is not valid for `kind`.
pub fn primitive_mesh(
    kind: Primitive,
    size_m: Vec3,
    color: LinearRgb,
) -> Result<Mesh, PrimitiveError> {
    let _ = (kind, size_m, color);
    todo!("issue #19: build primitive meshes")
}

/// Why a primitive could not be built.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PrimitiveError {
    /// `size_m` is not valid for this primitive kind.
    #[error("invalid size {size_m:?} for primitive {kind:?}: {reason}")]
    InvalidSize {
        /// The primitive kind.
        kind: Primitive,
        /// The rejected size in metres.
        size_m: [f32; 3],
        /// Why the size is invalid.
        reason: &'static str,
    },
}

#[cfg(test)]
mod tests;
