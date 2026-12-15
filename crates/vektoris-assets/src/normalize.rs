//! Normalisation of imported source models onto Vektoris conventions (+Y up, +Z
//! forward, metres, ground point at the origin), applied at load time.

use serde::{Deserialize, Serialize};
use vektoris_core::Transform;
use vektoris_core::glam::{Mat3, Quat, Vec3};

use crate::catalog::CatalogError;
use crate::gltf_import::{ImportedModel, ImportedNode};

/// How to bring a source file onto Vektoris axes and units.
///
/// Source axes are rotated onto Vektoris axes (+Y up, +Z forward), then the model is
/// scaled uniformly, then translated by `offset_m` so its ground point is at the origin:
/// `root = T(offset_m) · R(up→+Y, forward→+Z) · S(scale)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Normalization {
    /// Uniform scale factor from source units to metres; finite and > 0.
    pub scale: f32,
    /// The source axis that points up; mapped to +Y.
    pub up: Axis,
    /// The source axis the asset faces; mapped to +Z.
    pub forward: Axis,
    /// Translation in metres applied after rotation and scale.
    pub offset_m: [f32; 3],
}

/// A signed coordinate axis, serialised as `"+x"`, `"-x"`, `"+y"`, `"-y"`, `"+z"`, `"-z"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    /// `+x`.
    #[serde(rename = "+x")]
    PosX,
    /// `-x`.
    #[serde(rename = "-x")]
    NegX,
    /// `+y`.
    #[serde(rename = "+y")]
    PosY,
    /// `-y`.
    #[serde(rename = "-y")]
    NegY,
    /// `+z`.
    #[serde(rename = "+z")]
    PosZ,
    /// `-z`.
    #[serde(rename = "-z")]
    NegZ,
}

impl Axis {
    fn vector(self) -> Vec3 {
        match self {
            Axis::PosX => Vec3::X,
            Axis::NegX => Vec3::NEG_X,
            Axis::PosY => Vec3::Y,
            Axis::NegY => Vec3::NEG_Y,
            Axis::PosZ => Vec3::Z,
            Axis::NegZ => Vec3::NEG_Z,
        }
    }
}

impl Normalization {
    /// The root transform `T(offset_m) · R(up→+Y, forward→+Z) · S(scale)`.
    ///
    /// Returns `None` if `up` and `forward` are parallel or `scale` is not finite and > 0.
    pub fn root_transform(&self) -> Option<Transform> {
        if self.scale.is_nan() || self.scale.is_infinite() || self.scale <= 0.0 {
            return None;
        }
        let up = self.up.vector();
        let forward = self.forward.vector();
        let right = up.cross(forward);
        if right == Vec3::ZERO {
            return None;
        }
        // Rows of the rotation are the source axes that map to +X, +Y, +Z.
        let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, forward).transpose());
        Some(Transform::new(
            Vec3::from_array(self.offset_m),
            rotation,
            Vec3::splat(self.scale),
        ))
    }

    /// Wraps `model` in a new root node `"normalize"` carrying [`Self::root_transform`];
    /// the old roots become its children, meshes and other nodes are unchanged.
    ///
    /// # Errors
    /// [`CatalogError::InvalidNormalization`] if [`Self::root_transform`] is `None`.
    pub fn apply(&self, mut model: ImportedModel) -> Result<ImportedModel, CatalogError> {
        let local = self
            .root_transform()
            .ok_or_else(|| CatalogError::InvalidNormalization { id: String::new() })?;
        let new_index = model.nodes.len();
        let old_roots = std::mem::take(&mut model.roots);
        for &r in &old_roots {
            if let Some(node) = model.nodes.get_mut(r) {
                node.parent = Some(new_index);
            }
        }
        model.nodes.push(ImportedNode {
            name: Some("normalize".to_string()),
            parent: None,
            children: old_roots,
            local,
            meshes: Vec::new(),
        });
        model.roots = vec![new_index];
        Ok(model)
    }
}

#[cfg(test)]
mod tests;
