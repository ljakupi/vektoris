//! Building a [`Scene`] from a validated shot: every set and cast entry is resolved
//! (catalog ID, `file:` glTF, primitive or generator) and placed by its ground point.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use vektoris_assets::catalog::{Catalog, CatalogError};
use vektoris_assets::gltf_import::ImportError;
use vektoris_assets::search::SearchHit;
use vektoris_schema::ValidShot;

use crate::generators::GeneratorError;
use crate::primitives::PrimitiveError;
use crate::scene::{NodeId, Scene, SceneError};

/// A scene built from a shot, with the group node of every shot object.
#[derive(Debug, Clone)]
pub struct BuiltScene {
    /// The scene; its camera is a placeholder framing all objects.
    pub scene: Scene,
    /// Shot object ID (set and cast) to the object's group node.
    pub objects: BTreeMap<String, NodeId>,
}

/// Builds the scene of `shot`: resolves every set and cast entry and places it with the
/// root transform T(position_m) · R · S(scale) at its ground point.
///
/// Catalog assets come from `catalog`; `file:` paths are resolved relative to `shot_dir`.
///
/// # Errors
/// [`BuildError::AssetsMissing`] listing every unknown catalog ID with search
/// candidates; the other variants for unreadable files, catalog, primitive, generator
/// and scene errors.
pub fn build_scene(
    shot: &ValidShot,
    catalog: &Catalog,
    shot_dir: &Path,
) -> Result<BuiltScene, BuildError> {
    let _ = (shot, catalog, shot_dir);
    todo!("issue #21: build_scene")
}

/// Why a scene could not be built from a shot.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// One or more catalog IDs do not exist; every missing ID is listed.
    #[error("{} catalog asset(s) missing", .0.len())]
    AssetsMissing(Vec<MissingAsset>),
    /// A `file:` asset could not be imported.
    #[error("object `{object_id}`: cannot import file asset {}: {source}", path.display())]
    FileAsset {
        /// The shot object ID.
        object_id: String,
        /// The resolved path (`shot_dir` joined with the shot's relative path).
        path: PathBuf,
        /// The import error.
        source: ImportError,
    },
    /// A catalog asset could not be loaded.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// A primitive entry has a size its primitive cannot be built with.
    #[error("object `{object_id}`: {source}")]
    Primitive {
        /// The shot object ID.
        object_id: String,
        /// The primitive error.
        source: PrimitiveError,
    },
    /// A generator entry (room, ground) could not be generated.
    #[error("object `{object_id}`: {source}")]
    Generator {
        /// The shot object ID.
        object_id: String,
        /// The generator error.
        source: GeneratorError,
    },
    /// The scene graph rejected a node.
    #[error(transparent)]
    Scene(#[from] SceneError),
}

/// A catalog ID that does not exist, with search candidates.
#[derive(Debug, Clone, Serialize)]
pub struct MissingAsset {
    /// The shot object ID that references the asset.
    pub object_id: String,
    /// The asset reference as written in the shot, e.g. `"catalog:furniture/chair_wood_01"`.
    pub reference: String,
    /// Up to 5 catalog search hits for the reference's name in its category.
    pub candidates: Vec<SearchHit>,
}
