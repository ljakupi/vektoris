//! Translation, rotation and scale transform used by every crate.

use glam::{Mat4, Quat, Vec3};

/// An affine transform made of translation (metres), rotation and scale, applied as
/// `T · R · S` (scale first, then rotate, then translate).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Translation in metres.
    pub translation: Vec3,
    /// Rotation as a unit quaternion.
    pub rotation: Quat,
    /// Per-axis scale factor.
    pub scale: Vec3,
}

impl Transform {
    /// The identity transform: no translation, no rotation, unit scale.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Creates a transform from its parts.
    pub fn new(translation: Vec3, rotation: Quat, scale: Vec3) -> Self {
        let _ = (translation, rotation, scale);
        todo!()
    }

    /// Creates a pure translation.
    pub fn from_translation(translation: Vec3) -> Self {
        let _ = translation;
        todo!()
    }

    /// Returns the matrix `T · R · S`.
    pub fn to_mat4(&self) -> Mat4 {
        todo!()
    }

    /// Transforms a point (scale, then rotate, then translate).
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let _ = p;
        todo!()
    }

    /// Decomposes an affine matrix (e.g. a glTF node matrix).
    ///
    /// Returns `None` if the matrix has shear, a zero or negative-determinant scale, or
    /// non-finite values.
    pub fn from_mat4(m: Mat4) -> Option<Self> {
        let _ = m;
        todo!()
    }
}

impl Default for Transform {
    fn default() -> Self {
        todo!()
    }
}

#[cfg(test)]
mod tests;
