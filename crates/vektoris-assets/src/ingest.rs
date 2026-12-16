//! Ingestion of a source pack that a human placed in `catalog/staging/<pack>/`: copies
//! the files listed in a pack manifest (`catalog/packs/<pack>.json`) into
//! `catalog/core/<source>/<pack>/`, measures the normalised geometry and merges entries
//! into `catalog/index.json`.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vektoris_core::id::ObjectId;

use crate::catalog::{
    Catalog, CatalogEntry, CatalogError, CatalogIndex, DependencyFile, EntryKind, License, Location,
};
use crate::gltf_import::{ColorEncoding, ImportError, decode_uri, import_gltf_with_report};
use crate::normalize::{Axis, Normalization};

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
    /// Normalisation rule shared by every file of the pack; a file can set its own
    /// `forward` (see [`PackFile::forward`]).
    pub normalize: PackNormalization,
    /// Encoding of `baseColorFactor`; glTF says linear.
    #[serde(default, skip_serializing_if = "ColorEncoding::is_linear")]
    pub base_color_encoding: ColorEncoding,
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
    /// The source axis this file faces; overrides the pack's `normalize.forward`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forward: Option<Axis>,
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
/// Every file is imported (and its texture colours baked) before anything is written;
/// the entry files and the external buffers and images they reference are copied to
/// `core/<source>/<pack>/` and the entries are merged into `index.json`, sorted by ID.
/// Re-running with unchanged inputs leaves `index.json` byte-identical.
///
/// # Errors
/// See [`IngestError`]; on any error nothing is written.
pub fn ingest_pack(
    manifest: &Path,
    staging_root: &Path,
    catalog_root: &Path,
) -> Result<IngestReport, IngestError> {
    let text = std::fs::read_to_string(manifest).map_err(|e| io_error(manifest, &e))?;
    let pack: PackManifest = serde_json::from_str(&text).map_err(|e| IngestError::Manifest {
        path: manifest.to_path_buf(),
        message: e.to_string(),
    })?;
    let manifest_error = |message: String| IngestError::Manifest {
        path: manifest.to_path_buf(),
        message,
    };
    if pack.license.spdx != "CC0-1.0" {
        return Err(IngestError::DisallowedLicense {
            spdx: pack.license.spdx,
        });
    }
    for (what, name) in [("pack", &pack.pack), ("source", &pack.source)] {
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
            return Err(manifest_error(format!(
                "{what} {name:?} must be a plain directory name"
            )));
        }
    }
    let mut files = Vec::new();
    for file in &pack.files {
        let valid_id = file.id.split_once('/').is_some_and(|(category, name)| {
            ObjectId::new(category).is_ok() && ObjectId::new(name).is_ok()
        });
        if !valid_id {
            return Err(manifest_error(format!(
                "entry ID {:?} is not \"<category>/<name>\" in snake_case",
                file.id
            )));
        }
        let rel = normalize_relative(Path::new(&file.path)).ok_or_else(|| {
            manifest_error(format!(
                "file path {:?} must be relative and stay inside the staging directory",
                file.path
            ))
        })?;
        let source = staging_root.join(&rel);
        if !source.is_file() {
            return Err(IngestError::MissingSourceFile { path: source });
        }
        files.push((file, rel, source));
    }

    let catalog = Catalog::load(catalog_root)?;
    let mut index = catalog.index().clone();
    let pack_dir = format!("core/{}/{}", pack.source, pack.pack);

    // Import and measure everything first; nothing is written until all files passed.
    let mut copies: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut entries = Vec::new();
    let mut report = IngestReport::default();
    for (file, rel, source) in &files {
        let (model, fallbacks) =
            import_gltf_with_report(source).map_err(|e| IngestError::Import {
                path: source.clone(),
                source: e,
            })?;
        if let Some(fallback) = fallbacks.into_iter().next() {
            return Err(IngestError::TextureNotBaked {
                path: source.clone(),
                mesh: fallback.mesh,
                primitive: fallback.primitive,
                reason: fallback.reason,
            });
        }
        report
            .warnings
            .extend(model.warnings.iter().map(|w| format!("{}: {w}", file.path)));
        let mut normalize = Normalization {
            scale: pack.normalize.scale,
            up: pack.normalize.up,
            forward: file.forward.unwrap_or(pack.normalize.forward),
            offset_m: [0.0; 3],
        };
        let invalid = || CatalogError::InvalidNormalization {
            id: file.id.clone(),
        };
        let bounds = normalize
            .apply(model)
            .map_err(|_| invalid())?
            .bounds()
            .ok_or_else(|| IngestError::Import {
                path: source.clone(),
                source: ImportError::Gltf("the model contains no meshes".to_owned()),
            })?;
        normalize.offset_m = (-bounds.ground_point()).to_array();

        copies.insert(rel.clone(), source.clone());
        let mut pinned: BTreeMap<String, String> = BTreeMap::new();
        for dependency in dependencies(source, rel)? {
            let (dep_rel, dep_source) = dependency;
            if !dep_source.is_file() {
                return Err(IngestError::MissingSourceFile { path: dep_source });
            }
            let dep_bytes = std::fs::read(&dep_source).map_err(|e| io_error(&dep_source, &e))?;
            pinned.insert(
                format!("{pack_dir}/{}", slash_path(&dep_rel)),
                hex_sha256(&dep_bytes),
            );
            copies.insert(dep_rel, dep_source);
        }
        let bytes = std::fs::read(source).map_err(|e| io_error(source, &e))?;
        entries.push(CatalogEntry {
            id: file.id.clone(),
            kind: EntryKind::Prop,
            tags: file.tags.clone(),
            description: file.description.clone(),
            file: format!("{pack_dir}/{}", slash_path(rel)),
            location: Location::Core,
            normalize,
            // RED placeholder (#146): the manifest's setting is not used yet.
            base_color_encoding: ColorEncoding::Linear,
            dimensions_m: bounds.size().to_array(),
            sha256: hex_sha256(&bytes),
            license: pack.license.clone(),
            dependencies: pinned
                .into_iter()
                .map(|(path, sha256)| DependencyFile { path, sha256 })
                .collect(),
        });
    }

    for entry in entries {
        match index.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(existing) if *existing == entry => {}
            Some(existing) => {
                report.updated.push(entry.id.clone());
                *existing = entry;
            }
            None => {
                report.added.push(entry.id.clone());
                index.entries.push(entry);
            }
        }
    }
    index.entries.sort_by(|a, b| a.id.cmp(&b.id));

    let target = catalog_root.join(&pack_dir);
    for (rel, source) in &copies {
        let dest = target.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(parent, &e))?;
        }
        std::fs::copy(source, &dest).map_err(|e| io_error(&dest, &e))?;
    }
    write_index(catalog_root, &index)?;
    Ok(report)
}

/// Writes `index.json` as pretty JSON with a trailing newline.
fn write_index(catalog_root: &Path, index: &CatalogIndex) -> Result<(), IngestError> {
    let path = catalog_root.join("index.json");
    let mut text = serde_json::to_string_pretty(index).map_err(|e| IngestError::Io {
        path: path.clone(),
        message: e.to_string(),
    })?;
    text.push('\n');
    std::fs::write(&path, text).map_err(|e| io_error(&path, &e))
}

/// The external (non-`data:`) buffers and images of a glTF file as pairs of
/// (path relative to the staging root, absolute source path).
fn dependencies(source: &Path, rel: &Path) -> Result<Vec<(PathBuf, PathBuf)>, IngestError> {
    let gltf::Gltf { document, .. } =
        gltf::Gltf::open(source).map_err(|e| IngestError::Import {
            path: source.to_path_buf(),
            source: ImportError::Gltf(e.to_string()),
        })?;
    let mut uris: Vec<&str> = Vec::new();
    for buffer in document.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source() {
            uris.push(uri);
        }
    }
    for image in document.images() {
        if let gltf::image::Source::Uri { uri, .. } = image.source() {
            uris.push(uri);
        }
    }
    let rel_dir = rel.parent().unwrap_or(Path::new(""));
    let mut out = Vec::new();
    for uri in uris.into_iter().filter(|u| !u.starts_with("data:")) {
        let decoded = decode_uri(uri).map_err(|e| IngestError::Import {
            path: source.to_path_buf(),
            source: e,
        })?;
        let dep_rel =
            normalize_relative(&rel_dir.join(&decoded)).ok_or_else(|| IngestError::Io {
                path: source.to_path_buf(),
                message: format!("URI {uri:?} points outside the staging directory"),
            })?;
        let staging_root = staging_root_of(source, rel);
        out.push((dep_rel.clone(), staging_root.join(dep_rel)));
    }
    Ok(out)
}

/// The staging root, given a source file path and its path relative to that root.
fn staging_root_of(source: &Path, rel: &Path) -> PathBuf {
    let mut root = source.to_path_buf();
    for _ in rel.components() {
        root.pop();
    }
    root
}

/// Lexically normalises a relative path (removes `.`, resolves `..`); `None` if it is
/// absolute, empty or escapes its root.
pub(crate) fn normalize_relative(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// A relative path with `/` separators.
pub(crate) fn slash_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn io_error(path: &Path, e: &std::io::Error) -> IngestError {
    IngestError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    }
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
