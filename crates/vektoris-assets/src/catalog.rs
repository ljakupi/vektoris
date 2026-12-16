//! The asset catalog: the `index.json` format, loading, entry file resolution and
//! integrity checks.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vektoris_core::glam::Vec3;
use vektoris_core::id::ObjectId;

use crate::gltf_import::{
    ColorEncoding, ImportError, ImportedModel, decode_uri, import_gltf_encoded, validate_uri,
};
use crate::ingest::{normalize_relative, slash_path};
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
    /// Encoding of `baseColorFactor`; glTF says linear.
    #[serde(default, skip_serializing_if = "ColorEncoding::is_linear")]
    pub base_color_encoding: ColorEncoding,
    /// Size of the normalised bounds in metres (x, y, z).
    pub dimensions_m: [f32; 3],
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    /// License and attribution.
    pub license: License,
    /// External buffers and images the entry's file references, sorted by `path`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<DependencyFile>,
}

/// One file an entry's glTF references, pinned by hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyFile {
    /// Path relative to the catalog root, spelled like [`CatalogEntry::file`].
    pub path: String,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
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
        let path = root.join("index.json");
        let text = std::fs::read_to_string(&path).map_err(|e| CatalogError::Io {
            path: path.clone(),
            message: e.to_string(),
        })?;
        let index: CatalogIndex = serde_json::from_str(&text).map_err(|e| CatalogError::Parse {
            path: path.clone(),
            message: e.to_string(),
        })?;
        if index.format_version != 1 {
            return Err(CatalogError::UnsupportedFormatVersion {
                found: index.format_version,
            });
        }
        Ok(Self {
            root: root.to_path_buf(),
            index,
        })
    }

    /// Loads the bundled catalog (see [`bundled_dir`]), honouring `VEKTORIS_CATALOG_DIR`.
    ///
    /// # Errors
    /// As [`Catalog::load`].
    pub fn bundled() -> Result<Self, CatalogError> {
        Self::load(&bundled_dir(
            std::env::var_os("VEKTORIS_CATALOG_DIR").as_deref(),
        ))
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
        self.index.entries.iter().find(|e| e.id == id)
    }

    /// Absolute path of an entry's file: the catalog root joined with `file` after
    /// lexical normalisation (`.` and `name/..` removed). A `file` that is absolute,
    /// empty or escapes the root is joined unchanged; `verify()` reports it as
    /// `PATH_OUTSIDE_CATALOG`.
    pub fn entry_path(&self, entry: &CatalogEntry) -> PathBuf {
        match normalize_relative(Path::new(&entry.file)) {
            Some(rel) => self.root.join(rel),
            None => self.root.join(&entry.file),
        }
    }

    /// Imports an entry's file and applies its normalisation.
    ///
    /// # Errors
    /// [`CatalogError::UnknownId`], [`CatalogError::InvalidNormalization`] or
    /// [`CatalogError::Import`].
    pub fn load_model(&self, id: &str) -> Result<ImportedModel, CatalogError> {
        let entry = self
            .get(id)
            .ok_or_else(|| CatalogError::UnknownId(id.to_string()))?;
        let path = self.entry_path(entry);
        let model = import_gltf_encoded(&path, entry.base_color_encoding).map_err(|source| {
            CatalogError::Import {
                id: entry.id.clone(),
                path,
                source,
            }
        })?;
        entry
            .normalize
            .apply(model)
            .map_err(|_| CatalogError::InvalidNormalization {
                id: entry.id.clone(),
            })
    }

    /// Checks every entry.
    ///
    /// Issues are sorted by entry ID, then code; within the `DEPENDENCY_*`,
    /// `UNDECLARED_DEPENDENCY` and `PATH_OUTSIDE_CATALOG` codes of one entry, by path
    /// (or raw URI for `UNDECLARED_DEPENDENCY`) in byte order.
    pub fn verify(&self) -> Vec<IntegrityIssue> {
        let mut issues = Vec::new();
        for entry in self.entries() {
            self.verify_entry(entry, &mut issues);
        }
        issues.sort_by(|a, b| (&a.entry_id, a.code).cmp(&(&b.entry_id, b.code)));
        issues
    }

    /// Checks the declared dependency files and looks for undeclared ones.
    fn verify_dependencies(
        &self,
        entry: &CatalogEntry,
        entry_path: &Path,
        push: &mut impl FnMut(&'static str, String),
    ) {
        let id = entry.id.as_str();
        let mut declared: Vec<&DependencyFile> = entry.dependencies.iter().collect();
        declared.sort_by(|a, b| a.path.cmp(&b.path));
        for dep in &declared {
            let Some(rel) = normalize_relative(Path::new(&dep.path)) else {
                push(
                    "PATH_OUTSIDE_CATALOG",
                    format!(
                        "entry {id:?}: dependency path {:?} is absolute, empty or outside the catalog root",
                        dep.path
                    ),
                );
                continue;
            };
            match std::fs::read(self.root.join(rel)) {
                Err(e) => push(
                    "DEPENDENCY_MISSING",
                    format!("entry {id:?}: cannot read dependency {}: {e}", dep.path),
                ),
                Ok(bytes) => {
                    let actual = hex_sha256(&bytes);
                    if actual != dep.sha256 {
                        push(
                            "DEPENDENCY_HASH_MISMATCH",
                            format!(
                                "entry {id:?}: dependency {} has SHA-256 {actual}, index says {}",
                                dep.path, dep.sha256
                            ),
                        );
                    }
                }
            }
        }

        let Ok(gltf::Gltf { document, .. }) = gltf::Gltf::open(entry_path) else {
            return;
        };
        let mut uris: BTreeSet<&str> = BTreeSet::new();
        for buffer in document.buffers() {
            if let gltf::buffer::Source::Uri(uri) = buffer.source() {
                uris.insert(uri);
            }
        }
        for image in document.images() {
            if let gltf::image::Source::Uri { uri, .. } = image.source() {
                uris.insert(uri);
            }
        }
        let normalized_file = normalize_relative(Path::new(&entry.file));
        let file_dir = normalized_file
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""));
        for uri in uris {
            if uri.starts_with("data:") || validate_uri(uri).is_err() {
                continue;
            }
            let Ok(decoded) = decode_uri(uri) else {
                continue;
            };
            let Some(rel) = normalize_relative(&file_dir.join(decoded)) else {
                push(
                    "UNDECLARED_DEPENDENCY",
                    format!(
                        "entry {id:?}: {} references {uri:?}, which resolves outside the catalog root and cannot be listed in dependencies",
                        entry.file
                    ),
                );
                continue;
            };
            let spelled = slash_path(&rel);
            if !declared.iter().any(|d| d.path == spelled) {
                push(
                    "UNDECLARED_DEPENDENCY",
                    format!(
                        "entry {id:?}: {} references {uri:?}, which is not listed in dependencies",
                        entry.file
                    ),
                );
            }
        }
    }

    fn verify_entry(&self, entry: &CatalogEntry, issues: &mut Vec<IntegrityIssue>) {
        let mut push = |code: &'static str, message: String| {
            issues.push(IntegrityIssue {
                entry_id: entry.id.clone(),
                code,
                message,
            });
        };
        let id = entry.id.as_str();

        let valid_id = id.split_once('/').is_some_and(|(category, name)| {
            ObjectId::new(category).is_ok() && ObjectId::new(name).is_ok()
        });
        if !valid_id {
            push(
                "INVALID_ID",
                format!("entry ID {id:?} is not \"<category>/<name>\" in snake_case"),
            );
        }
        if self.entries().iter().filter(|e| e.id == entry.id).count() > 1 {
            push(
                "DUPLICATE_ID",
                format!("entry ID {id:?} is used by more than one entry"),
            );
        }
        if entry.license.spdx != "CC0-1.0" {
            push(
                "DISALLOWED_LICENSE",
                format!(
                    "entry {id:?} has license {:?}; only CC0-1.0 is allowed",
                    entry.license.spdx
                ),
            );
        }
        let normalization_ok = entry.normalize.root_transform().is_some();
        if !normalization_ok {
            push(
                "INVALID_NORMALIZATION",
                format!(
                    "entry {id:?}: scale must be a finite number > 0 and up/forward must not be parallel"
                ),
            );
        }

        if normalize_relative(Path::new(&entry.file)).is_none() {
            push(
                "PATH_OUTSIDE_CATALOG",
                format!(
                    "entry {id:?}: file {:?} is absolute, empty or outside the catalog root",
                    entry.file
                ),
            );
            return;
        }
        let path = self.entry_path(entry);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                push(
                    "MISSING_FILE",
                    format!("entry {id:?}: cannot read {}: {e}", path.display()),
                );
                return;
            }
        };
        let actual = hex_sha256(&bytes);
        if actual != entry.sha256 {
            push(
                "HASH_MISMATCH",
                format!(
                    "entry {id:?}: {} has SHA-256 {actual}, index says {}",
                    entry.file, entry.sha256
                ),
            );
        }

        self.verify_dependencies(entry, &path, &mut push);

        let model = match import_gltf_encoded(&path, entry.base_color_encoding) {
            Ok(m) => m,
            Err(source) => {
                push(
                    "IMPORT_FAILED",
                    format!("entry {id:?}: cannot import {}: {source}", entry.file),
                );
                return;
            }
        };
        if !normalization_ok {
            return;
        }
        let Ok(model) = entry.normalize.apply(model) else {
            return;
        };
        let Some(bounds) = model.bounds() else {
            return;
        };
        let size = bounds.size();
        let recorded = Vec3::from_array(entry.dimensions_m);
        if (size - recorded).abs().max_element() > TOLERANCE_M {
            push(
                "DIMENSIONS_MISMATCH",
                format!(
                    "entry {id:?}: recorded dimensions_m {:?} but the normalised model is [{}, {}, {}]",
                    entry.dimensions_m, size.x, size.y, size.z
                ),
            );
        }
        let ground = bounds.ground_point();
        if ground.length() > TOLERANCE_M {
            push(
                "GROUND_POINT_OFFSET",
                format!(
                    "entry {id:?}: normalised ground point is [{}, {}, {}], expected the origin",
                    ground.x, ground.y, ground.z
                ),
            );
        }
    }
}

/// The override directory if given, else the repository's `catalog/` directory (located
/// from `CARGO_MANIFEST_DIR` at compile time).
pub fn bundled_dir(override_dir: Option<&OsStr>) -> PathBuf {
    match override_dir {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog"),
    }
}

/// Tolerance for dimension and ground-point checks: 1 mm.
const TOLERANCE_M: f32 = 0.001;

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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
