//! The asset catalog: the `index.json` format, loading, entry file resolution and
//! integrity checks.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::gltf_import::{ImportError, ImportedModel};
use crate::normalize::Normalization;

/// The contents of a catalog's `index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogIndex {
    /// Index format version; only `1` is supported.
    pub format_version: u32,
    /// The catalog entries.
    pub entries: Vec<CatalogEntry>,
}

/// One catalog entry: a source file plus how to normalise it, its dimensions and license.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    /// `"<category>/<name>"`, both parts `snake_case` object IDs.
    pub id: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// Search tags.
    pub tags: Vec<String>,
    /// Short human-readable description.
    pub description: String,
    /// Path of the source file relative to the catalog root.
    pub file: String,
    /// Whether the file is bundled or downloaded.
    pub location: Location,
    /// Normalisation applied at load.
    pub normalize: Normalization,
    /// Size of the normalised bounds in metres (x, y, z).
    pub dimensions_m: [f32; 3],
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    /// License and attribution.
    pub license: License,
}

/// Kind of catalog entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// A static prop.
    Prop,
}

/// Where an entry's file lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    /// Bundled with the repository (core set).
    Core,
    /// Downloaded on demand (full set).
    Full,
}

/// License and attribution of an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct License {
    /// SPDX license identifier, e.g. `"CC0-1.0"`.
    pub spdx: String,
    /// Author or creator.
    pub author: String,
    /// Name of the source (pack or site).
    pub source_name: String,
    /// URL of the source.
    pub source_url: String,
}

/// A loaded catalog: its root directory and parsed index.
#[derive(Debug, Clone)]
pub struct Catalog {
    root: PathBuf,
    index: CatalogIndex,
}

impl Catalog {
    /// Loads `<root>/index.json`.
    ///
    /// # Errors
    /// [`CatalogError::Io`], [`CatalogError::Parse`] or
    /// [`CatalogError::UnsupportedFormatVersion`].
    pub fn load(root: &Path) -> Result<Self, CatalogError> {
        let _ = root;
        todo!()
    }

    /// Loads the bundled catalog (see [`bundled_dir`]), honouring `VEKTORIS_CATALOG_DIR`.
    ///
    /// # Errors
    /// As [`Catalog::load`].
    pub fn bundled() -> Result<Self, CatalogError> {
        todo!()
    }

    /// The catalog root directory, as passed to [`Catalog::load`].
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The parsed index.
    pub fn index(&self) -> &CatalogIndex {
        &self.index
    }

    /// All entries in index order.
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.index.entries
    }

    /// The first entry with the given ID.
    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        let _ = id;
        todo!()
    }

    /// Absolute path of an entry's file.
    pub fn entry_path(&self, entry: &CatalogEntry) -> PathBuf {
        let _ = entry;
        todo!()
    }

    /// Imports an entry's file and applies its normalisation.
    ///
    /// # Errors
    /// [`CatalogError::UnknownId`], [`CatalogError::InvalidNormalization`] or
    /// [`CatalogError::Import`].
    pub fn load_model(&self, id: &str) -> Result<ImportedModel, CatalogError> {
        let _ = id;
        todo!()
    }

    /// Checks every entry; issues are sorted by entry ID, then code.
    pub fn verify(&self) -> Vec<IntegrityIssue> {
        todo!()
    }
}

/// The override directory if given, else the repository's `catalog/` directory (located
/// from `CARGO_MANIFEST_DIR` at compile time).
pub fn bundled_dir(override_dir: Option<&OsStr>) -> PathBuf {
    let _ = override_dir;
    todo!()
}

/// One integrity problem of a catalog entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct IntegrityIssue {
    /// The entry's ID as written in the index.
    pub entry_id: String,
    /// Stable code, e.g. `"HASH_MISMATCH"`.
    pub code: &'static str,
    /// Human-readable explanation.
    pub message: String,
}

/// Errors from loading a catalog or an entry's model.
#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    /// A file could not be read.
    #[error("cannot read {path}: {message}")]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying I/O error message.
        message: String,
    },
    /// Invalid JSON or unknown field; `message` is serde_json's (names the field).
    #[error("invalid catalog index {path}: {message}")]
    Parse {
        /// The index file.
        path: PathBuf,
        /// The parser's message.
        message: String,
    },
    /// The index has a `format_version` other than 1.
    #[error("unsupported catalog format_version {found} (supported: 1)")]
    UnsupportedFormatVersion {
        /// The version found.
        found: u32,
    },
    /// No entry has this ID.
    #[error("unknown catalog ID {0:?}")]
    UnknownId(String),
    /// The entry's normalisation is invalid (parallel axes or bad scale).
    #[error("invalid normalisation for catalog entry {id:?}")]
    InvalidNormalization {
        /// The entry ID.
        id: String,
    },
    /// The entry's file could not be imported.
    #[error("cannot import catalog entry {id:?} from {path}: {source}")]
    Import {
        /// The entry ID.
        id: String,
        /// The file.
        path: PathBuf,
        /// The importer's error.
        #[source]
        source: ImportError,
    },
}
