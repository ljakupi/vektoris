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
        Self {
            translation,
            rotation,
            scale,
        }
    }

    /// Creates a pure translation.
    pub fn from_translation(translation: Vec3) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// Returns the matrix `T · R · S`.
    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Transforms a point (scale, then rotate, then translate).
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        self.to_mat4().transform_point3(p)
    }

    /// Decomposes an affine matrix (e.g. a glTF node matrix).
    ///
    /// Returns `None` if the matrix has shear, a zero or negative-determinant scale, or
    /// non-finite values.
    pub fn from_mat4(m: Mat4) -> Option<Self> {
        if !m.is_finite() || m.determinant() <= 0.0 {
            return None;
        }
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        if !(scale.is_finite() && rotation.is_finite() && translation.is_finite())
            || scale.min_element() <= 1e-8
        {
            return None;
        }
        let t = Self::new(translation, rotation, scale);
        // Shear check: recomposing must reproduce the input.
        let tol = 1e-4 * (1.0 + scale.max_element());
        let faithful = m
            .to_cols_array()
            .iter()
            .zip(t.to_mat4().to_cols_array().iter())
            .all(|(a, b)| (a - b).abs() <= tol);
        faithful.then_some(t)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[cfg(test)]
mod tests;
