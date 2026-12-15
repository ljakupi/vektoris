//! The unified error type of the facade and its serialisable report.

use serde::Serialize;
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
    #[error("shot has schema issues")]
    Invalid(Vec<SchemaIssue>),
    /// The asset catalog could not be loaded or an entry could not be read.
    #[error(transparent)]
    Catalog(CatalogError),
    /// One or more catalog IDs referenced by the shot do not exist.
    #[error("catalog assets missing")]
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
        let _ = error;
        todo!("#23: map LoadError::Schema → Error::Schema, Invalid → Error::Invalid")
    }
}

impl From<BuildError> for Error {
    fn from(error: BuildError) -> Self {
        let _ = error;
        todo!("#23: map AssetsMissing → AssetsMissing, Catalog → Catalog, other → Build")
    }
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
    pub fn report(&self) -> Vec<ErrorReport> {
        todo!("#23: map every variant to its stable code")
    }
}
