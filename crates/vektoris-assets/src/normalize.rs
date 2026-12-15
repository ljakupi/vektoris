//! Normalisation of imported source models onto Vektoris conventions (+Y up, +Z
//! forward, metres, ground point at the origin), applied at load time.

use serde::{Deserialize, Serialize};
use vektoris_core::Transform;

use crate::catalog::CatalogError;
use crate::gltf_import::ImportedModel;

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

impl Normalization {
    /// The root transform `T(offset_m) · R(up→+Y, forward→+Z) · S(scale)`.
    ///
    /// Returns `None` if `up` and `forward` are parallel or `scale` is not finite and > 0.
    pub fn root_transform(&self) -> Option<Transform> {
        todo!()
    }

    /// Wraps `model` in a new root node `"normalize"` carrying [`Self::root_transform`];
    /// the old roots become its children, meshes and other nodes are unchanged.
    ///
    /// # Errors
    /// [`CatalogError::InvalidNormalization`] if [`Self::root_transform`] is `None`.
    pub fn apply(&self, model: ImportedModel) -> Result<ImportedModel, CatalogError> {
        let _ = model;
        todo!()
    }
}

#[cfg(test)]
mod tests;
