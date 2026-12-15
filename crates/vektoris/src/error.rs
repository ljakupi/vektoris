//! The unified error type of the facade and its serialisable report.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use vektoris_assets::catalog::CatalogError;
use vektoris_assets::gltf_import::ImportError;
use vektoris_camera::CameraError;
use vektoris_render::RenderError;
use vektoris_scene::{BuildError, MissingAsset, SceneError};
use vektoris_schema::{LoadError, SchemaError, SchemaIssue};

/// Everything that can go wrong in a facade call.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Importing a glTF file failed (missing file, invalid glTF, unsupported data).
    #[error(transparent)]
    Import(#[from] ImportError),
    /// Building the scene failed.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// Creating the camera failed (invalid lens, degenerate framing).
    #[error(transparent)]
    Camera(#[from] CameraError),
    /// Rendering failed (no GPU, invalid size, GPU error).
    #[error(transparent)]
    Render(#[from] RenderError),
    /// The shot file could not be read or parsed.
    #[error(transparent)]
    Schema(SchemaError),
    /// The shot parsed but violates semantic rules; every issue is listed.
    #[error("{}", invalid_message(.0))]
    Invalid(Vec<SchemaIssue>),
    /// The asset catalog could not be loaded or an entry could not be read.
    #[error(transparent)]
    Catalog(CatalogError),
    /// One or more catalog IDs referenced by the shot do not exist.
    #[error("{}", missing_message(.0))]
    AssetsMissing(Vec<MissingAsset>),
    /// Building the scene from the shot failed.
    #[error(transparent)]
    Build(BuildError),
    /// The requested time is not finite or outside `[0, duration_s)`.
    #[error("time_s {time_s} is outside [0, {duration_s})")]
    InvalidTime {
        /// The requested time in seconds.
        time_s: f64,
        /// The shot duration in seconds.
        duration_s: f64,
    },
}

impl From<LoadError> for Error {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::Schema(e) => Self::Schema(e),
            LoadError::Invalid(issues) => Self::Invalid(issues),
        }
    }
}

impl From<BuildError> for Error {
    fn from(error: BuildError) -> Self {
        match error {
            BuildError::AssetsMissing(v) => Self::AssetsMissing(v),
            BuildError::Catalog(e) => Self::Catalog(e),
            other => Self::Build(other),
        }
    }
}

/// `Display` text of [`Error::Invalid`]: issue count and the first issue.
fn invalid_message(issues: &[SchemaIssue]) -> String {
    match issues.first() {
        Some(first) => format!(
            "shot has {} schema issue(s); first: {}: {}",
            issues.len(),
            first.path,
            first.message
        ),
        None => "shot has 0 schema issue(s)".to_owned(),
    }
}

/// `Display` text of [`Error::AssetsMissing`]; identical to [`BuildError::AssetsMissing`].
fn missing_message(missing: &[MissingAsset]) -> String {
    let list: Vec<String> = missing
        .iter()
        .map(|m| format!("{} ({})", m.object_id, m.reference))
        .collect();
    let noun = if missing.len() == 1 {
        "asset"
    } else {
        "assets"
    };
    format!(
        "{} catalog {noun} missing: {}",
        missing.len(),
        list.join(", ")
    )
}

/// A structured, serialisable description of one error, shared by the CLI and MCP.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ErrorReport {
    /// Stable `SCREAMING_SNAKE_CASE` code (see `docs/agent-guide.md` §8.3).
    pub code: String,
    /// Human-readable message.
    pub message: String,
    /// Code-specific fields; always a JSON object.
    pub details: serde_json::Value,
}

impl Error {
    /// The reports of this error: one per issue for [`Error::Invalid`], one per missing
    /// asset for [`Error::AssetsMissing`], one otherwise.
    ///
    /// The codes are listed in `docs/agent-guide.md` §8.3 and are stable.
    pub fn report(&self) -> Vec<ErrorReport> {
        if let Some((code, details)) = self.single_report() {
            return vec![ErrorReport {
                code: code.to_owned(),
                message: self.to_string(),
                details,
            }];
        }
        match self {
            Self::Invalid(issues) => issues
                .iter()
                .map(|issue| ErrorReport {
                    code: issue.code.to_owned(),
                    message: issue.message.clone(),
                    details: json!({ "path": issue.path, "fix": issue.fix }),
                })
                .collect(),
            Self::AssetsMissing(assets) => assets
                .iter()
                .map(|asset| ErrorReport {
                    code: "ASSET_MISSING".to_owned(),
                    message: format!(
                        "object `{}`: catalog asset missing ({})",
                        asset.object_id, asset.reference
                    ),
                    details: serde_json::to_value(asset).unwrap_or_else(|_| json!({})),
                })
                .collect(),
            // `single_report` returned `Some` for every other variant.
            _ => Vec::new(),
        }
    }

    /// Code and details of every variant that yields a single report; `None` for the
    /// per-item variants. Exhaustive: a new variant cannot be added without a code.
    fn single_report(&self) -> Option<(&'static str, Value)> {
        Some(match self {
            Self::Invalid(_) | Self::AssetsMissing(_) => return None,
            Self::Schema(e) => match e {
                SchemaError::Io { .. } => ("SHOT_UNREADABLE", json!({})),
                SchemaError::Syntax { .. }
                | SchemaError::Field { .. }
                | SchemaError::UnsupportedExtension { .. } => ("SHOT_PARSE_ERROR", json!({})),
            },
            Self::Catalog(e) => catalog_code(e),
            Self::Build(e) => match e {
                BuildError::AssetsMissing(_) => ("ASSET_MISSING", json!({})),
                BuildError::FileAsset {
                    object_id, path, ..
                } => (
                    "FILE_ASSET_FAILED",
                    json!({ "object_id": object_id, "path": path_string(path) }),
                ),
                BuildError::Catalog(e) => catalog_code(e),
                BuildError::Primitive { object_id, .. } => {
                    ("PRIMITIVE_FAILED", json!({ "object_id": object_id }))
                }
                BuildError::Generator { object_id, .. } => {
                    ("GENERATOR_FAILED", json!({ "object_id": object_id }))
                }
                BuildError::Scene(_) => ("SCENE_ERROR", json!({})),
                BuildError::Camera(e) => camera_code(e),
            },
            Self::Camera(e) => camera_code(e),
            Self::Scene(_) => ("SCENE_ERROR", json!({})),
            Self::Import(e) => (
                "IMPORT_FAILED",
                match e {
                    ImportError::Io { path, .. } => json!({ "path": path_string(path) }),
                    _ => json!({}),
                },
            ),
            Self::Render(e) => match e {
                RenderError::InvalidSize {
                    width_px,
                    height_px,
                    max_px,
                } => (
                    "INVALID_OUTPUT_SIZE",
                    json!({ "width_px": width_px, "height_px": height_px, "max_px": max_px }),
                ),
                RenderError::NoAdapter(_) | RenderError::DeviceRequest(_) => {
                    ("GPU_UNAVAILABLE", json!({}))
                }
                RenderError::Readback(_) | RenderError::Gpu(_) => ("GPU_ERROR", json!({})),
                RenderError::Io(_) => ("IO_ERROR", json!({})),
            },
            Self::InvalidTime { time_s, duration_s } => (
                "INVALID_TIME",
                json!({ "time_s": time_s, "duration_s": duration_s }),
            ),
        })
    }
}

fn path_string(path: &Path) -> String {
    path.display().to_string()
}

fn camera_code(error: &CameraError) -> (&'static str, Value) {
    match error {
        CameraError::InvalidLens { reason } => ("INVALID_LENS", json!({ "reason": reason })),
        CameraError::DegenerateLookAt => ("DEGENERATE_LOOK_AT", json!({})),
        CameraError::InvalidAspect { aspect } => ("INVALID_ASPECT", json!({ "aspect": aspect })),
    }
}

fn catalog_code(error: &CatalogError) -> (&'static str, Value) {
    match error {
        CatalogError::Io { .. }
        | CatalogError::Parse { .. }
        | CatalogError::UnsupportedFormatVersion { .. } => ("CATALOG_UNAVAILABLE", json!({})),
        CatalogError::UnknownId(id) => (
            "ASSET_MISSING",
            json!({ "reference": format!("catalog:{id}") }),
        ),
        CatalogError::InvalidNormalization { id } => ("INVALID_NORMALIZATION", json!({ "id": id })),
        CatalogError::Import { id, path, .. } => (
            "IMPORT_FAILED",
            json!({ "id": id, "path": path_string(path) }),
        ),
    }
}
