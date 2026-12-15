//! Loading shot files and rendering a still from a shot.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use vektoris_render::Shading;
use vektoris_schema::ValidShot;

use crate::error::Error;

/// Reads, parses and validates the `.json` or `.ron` shot file at `path`.
///
/// # Errors
/// [`Error::Schema`] if the file cannot be read or parsed, [`Error::Invalid`] with every
/// schema issue if it violates semantic rules.
pub fn load_shot(path: &Path) -> Result<ValidShot, Error> {
    let _ = path;
    todo!("#23: load_shot")
}

/// Options for [`render_shot_still`].
#[derive(Debug, Clone)]
pub struct ShotStillOptions {
    /// Time in seconds; must be finite and in `[0, duration_s)`. Default 0.
    pub time_s: f64,
    /// Shading mode. Default `Shading::Flat`.
    pub shading: Shading,
    /// Catalog root; `None` = `Catalog::bundled()` (honours `VEKTORIS_CATALOG_DIR`).
    pub catalog: Option<PathBuf>,
}

impl Default for ShotStillOptions {
    /// `time_s: 0.0`, `shading: Shading::Flat`, `catalog: None`.
    fn default() -> Self {
        todo!("#23: ShotStillOptions::default")
    }
}

/// Loads the shot at `path`, builds its scene and renders one still at the shot's output
/// size.
///
/// # Errors
/// Every [`Error`] variant except [`Error::Import`] can occur; see
/// [`Error::report`] for the stable codes.
pub fn render_shot_still(path: &Path, options: &ShotStillOptions) -> Result<RgbaImage, Error> {
    let _ = (path, options);
    todo!("#23: render_shot_still")
}
