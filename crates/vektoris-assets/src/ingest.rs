//! Ingestion of a source pack that a human placed in `catalog/staging/<pack>/`: copies
//! the files listed in a pack manifest (`catalog/packs/<pack>.json`) into
//! `catalog/core/<source>/<pack>/`, measures the normalised geometry and merges entries
//! into `catalog/index.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogError, License};
use crate::gltf_import::ImportError;
use crate::normalize::Axis;

/// A pack manifest (`catalog/packs/<pack>.json`), curated by an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    /// Pack name, a directory name below `core/<source>/`.
    pub pack: String,
    /// Source name, a directory name below `core/`.
    pub source: String,
    /// License and attribution, copied into every entry; only `CC0-1.0` is accepted.
    pub license: License,
    /// Normalisation rule shared by every file of the pack.
    pub normalize: PackNormalization,
    /// The files to ingest.
    pub files: Vec<PackFile>,
}

/// The pack-wide normalisation rule; `offset_m` is computed per file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackNormalization {
    /// Uniform scale factor from source units to metres.
    pub scale: f32,
    /// The source axis that points up.
    pub up: Axis,
    /// The source axis the assets face.
    pub forward: Axis,
}

/// One file of a pack manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackFile {
    /// Path of the `.gltf`/`.glb` file relative to the staging root.
    pub path: String,
    /// Target catalog ID, `"<category>/<name>"`.
    pub id: String,
    /// Search tags.
    pub tags: Vec<String>,
    /// Short human-readable description.
    pub description: String,
}

/// What an ingestion run changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IngestReport {
    /// IDs of entries that were not in the index before.
    pub added: Vec<String>,
    /// IDs of entries that were in the index and changed.
    pub updated: Vec<String>,
    /// Importer warnings per file.
    pub warnings: Vec<String>,
}

/// Ingests the pack described by `manifest` from `staging_root` into `catalog_root`.
///
/// # Errors
/// See [`IngestError`]; on any error nothing is written.
pub fn ingest_pack(
    manifest: &Path,
    staging_root: &Path,
    catalog_root: &Path,
) -> Result<IngestReport, IngestError> {
    let _ = (manifest, staging_root, catalog_root);
    todo!("issue #17: ingest_pack")
}

/// Why a pack could not be ingested.
#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    /// A file could not be read or written.
    #[error("cannot access {path}: {message}")]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying I/O error message.
        message: String,
    },
    /// The manifest is invalid JSON or has an unknown field.
    #[error("invalid pack manifest {path}: {message}")]
    Manifest {
        /// The manifest file.
        path: PathBuf,
        /// The parser's message.
        message: String,
    },
    /// The pack license is not `CC0-1.0`.
    #[error("pack license {spdx:?} is not allowed; only CC0-1.0 is accepted")]
    DisallowedLicense {
        /// The SPDX identifier found.
        spdx: String,
    },
    /// A file listed in the manifest does not exist in the staging directory.
    #[error("source file {path} listed in the manifest does not exist")]
    MissingSourceFile {
        /// The missing file.
        path: PathBuf,
    },
    /// A source file could not be imported.
    #[error("cannot import {path}: {source}")]
    Import {
        /// The source file.
        path: PathBuf,
        /// The importer's error.
        #[source]
        source: ImportError,
    },
    /// A base-colour texture could not be baked (no UVs, unreadable or unsupported image).
    #[error("{path}: texture of mesh {mesh} primitive {primitive} could not be baked: {reason}")]
    TextureNotBaked {
        /// The source file.
        path: PathBuf,
        /// glTF mesh index.
        mesh: usize,
        /// Primitive index within the mesh.
        primitive: usize,
        /// Why the texture could not be baked.
        reason: String,
    },
    /// A catalog error (e.g. the existing index cannot be read).
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}
