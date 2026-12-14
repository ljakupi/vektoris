//! Import of static glTF 2.0 models (`.gltf` with external buffers, `.glb`) into
//! `vektoris-core` meshes and a node hierarchy.
//!
//! Only the default scene (or scene 0) is imported. Each triangle primitive becomes one
//! [`Mesh`] with the material's `baseColorFactor` RGB as linear base colour (glTF default
//! white without a material); textures, vertex colours and extensions are ignored.
//! Skins and animations are not imported here.

use std::path::{Path, PathBuf};

use vektoris_core::Transform;
use vektoris_core::geometry::Aabb;
use vektoris_core::mesh::{Mesh, MeshError};

/// A static model imported from a glTF file.
#[derive(Debug, Clone)]
pub struct ImportedModel {
    /// One mesh per imported triangle primitive.
    pub meshes: Vec<Mesh>,
    /// Nodes of the imported scene; `parent`, `children` and `roots` index into this list.
    pub nodes: Vec<ImportedNode>,
    /// Indices of the scene's root nodes, in scene order.
    pub roots: Vec<usize>,
    /// Non-fatal problems, such as skipped non-triangle primitives.
    pub warnings: Vec<String>,
}

/// One node of an imported glTF scene.
#[derive(Debug, Clone)]
pub struct ImportedNode {
    /// The glTF node name, if any.
    pub name: Option<String>,
    /// Index of the parent node in [`ImportedModel::nodes`], `None` for roots.
    pub parent: Option<usize>,
    /// Indices of the child nodes in [`ImportedModel::nodes`].
    pub children: Vec<usize>,
    /// Transform relative to the parent node.
    pub local: Transform,
    /// Indices into [`ImportedModel::meshes`] drawn at this node.
    pub meshes: Vec<usize>,
}

impl ImportedModel {
    /// World-space bounds of all meshes through the node hierarchy; `None` if no meshes.
    pub fn bounds(&self) -> Option<Aabb> {
        todo!()
    }
}

/// Imports the default scene (or scene 0) of a `.gltf` or `.glb` file.
///
/// # Errors
/// Returns an [`ImportError`] if the file cannot be read or parsed, has no scene, a
/// primitive has no positions, a required extension is unsupported, or mesh data is
/// invalid.
pub fn import_gltf(path: &Path) -> Result<ImportedModel, ImportError> {
    let _ = path;
    todo!()
}

/// Why a glTF file could not be imported.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file (or one of its buffers) could not be read.
    #[error("cannot read {path}: {message}")]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying I/O error message.
        message: String,
    },
    /// The file is not valid glTF.
    #[error("invalid glTF: {0}")]
    Gltf(String),
    /// The file contains no scene.
    #[error("glTF file has no scene")]
    NoScene,
    /// A primitive has no `POSITION` attribute.
    #[error("mesh {mesh} primitive {primitive} has no POSITION attribute")]
    MissingPositions {
        /// glTF mesh index.
        mesh: usize,
        /// Primitive index within the mesh.
        primitive: usize,
    },
    /// The file requires an extension that is not supported (e.g. Draco compression).
    #[error("glTF file requires unsupported extension {0}")]
    RequiredExtension(String),
    /// Mesh data was rejected by core mesh validation.
    #[error("invalid mesh data: {0}")]
    InvalidMesh(MeshError),
}
