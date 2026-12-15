//! Public facade of Vektoris: re-exports the stable API of the library crates.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

mod error;
mod preview;
mod shot;
mod still;
mod validate;

pub use error::{Error, ErrorReport};
pub use image::RgbaImage;
pub use preview::{PreviewOptions, preview_shot};
pub use shot::{ShotStillOptions, load_shot, render_shot_still};
pub use still::{StillOptions, render_gltf_still};
pub use validate::{ValidateOptions, validate_shot, validation_input};
pub use vektoris_assets::catalog::CatalogError;
pub use vektoris_assets::gltf_import::ImportError;
pub use vektoris_assets::search::SearchHit;
pub use vektoris_camera::{Camera, CameraError, Lens};
pub use vektoris_render::{
    ContactSheet, Panel, PanelKind, RenderError, RenderSettings, Shading, save_png,
};
pub use vektoris_scene::{BuildError, MissingAsset, SceneError};
pub use vektoris_schema::{
    SchemaError, SchemaIssue, ValidShot, shot_json_schema, shot_json_schema_string,
};
pub use vektoris_validate::{Diagnostic, ObjectKind, Report, Severity, TimeRange, ValidateError};
