//! Translation, rotation and scale transform used by every crate.

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};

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
        self.rotation * (self.scale * p) + self.translation
    }

    /// Decomposes an affine matrix (e.g. a glTF node matrix) into `T · R · S`.
    ///
    /// Returns `None` if any value is non-finite, the bottom row is not `(0, 0, 0, 1)`
    /// within `1e-6`, a column of the 3×3 part has length `<= 1e-8`, the determinant of
    /// the 3×3 part is `<= 0` (mirror), or two normalised columns have `|dot| > 1e-4`
    /// (shear). The checks do not depend on the scale. The returned rotation is normalised.
    pub fn from_mat4(m: Mat4) -> Option<Self> {
        if !m.is_finite() {
            return None;
        }
        let bottom = Vec4::new(m.x_axis.w, m.y_axis.w, m.z_axis.w, m.w_axis.w);
        if (bottom - Vec4::W).abs().max_element() > 1e-6 {
            return None;
        }
        let cols = Mat3::from_mat4(m);
        let scale = Vec3::new(
            cols.x_axis.length(),
            cols.y_axis.length(),
            cols.z_axis.length(),
        );
        if !scale.is_finite() || scale.min_element() <= 1e-8 || cols.determinant() <= 0.0 {
            return None;
        }
        let n0 = cols.x_axis / scale.x;
        let n1 = cols.y_axis / scale.y;
        let n2 = cols.z_axis / scale.z;
        if n0.dot(n1).abs() > 1e-4 || n0.dot(n2).abs() > 1e-4 || n1.dot(n2).abs() > 1e-4 {
            return None;
        }
        let rotation = Quat::from_mat3(&Mat3::from_cols(n0, n1, n2)).normalize();
        if !rotation.is_finite() {
            return None;
        }
        Some(Self::new(m.w_axis.truncate(), rotation, scale))
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[cfg(test)]
mod tests;
