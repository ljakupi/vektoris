//! Previewing a shot: camera panels at chosen times plus a plan and an elevation,
//! composed into one contact sheet.

use std::path::{Path, PathBuf};

use vektoris_render::{ContactSheet, Shading};

use crate::error::Error;

/// Options for [`preview_shot`].
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewOptions {
    /// Times of the camera panels in seconds, each in `[0, duration_s)`. Default `[0.0]`.
    pub times_s: Vec<f64>,
    /// Width of each panel in pixels. Default 480.
    pub cell_width_px: u32,
    /// Shading of all panels. Default `Shading::Flat`.
    pub shading: Shading,
    /// Object labels on plan and elevation. Default true.
    pub labels: bool,
    /// Catalog directory; `None` uses the bundled catalog.
    pub catalog: Option<PathBuf>,
}

impl Default for PreviewOptions {
    /// `times_s: [0.0]`, `cell_width_px: 480`, `shading: Shading::Flat`, `labels: true`,
    /// `catalog: None`.
    fn default() -> Self {
        todo!()
    }
}

/// Loads and builds the shot at `path` and renders its contact sheet: one camera panel
/// per entry of `options.times_s` (in that order), then the plan and the elevation.
///
/// # Errors
/// [`Error::Schema`] or [`Error::Invalid`] if the shot cannot be loaded;
/// [`Error::Catalog`] if the catalog cannot be loaded; [`Error::AssetsMissing`] or
/// [`Error::Build`] if the scene cannot be built; [`Error::InvalidTime`] if the list of
/// times is empty (`time_s` NaN) or a time is not finite or outside `[0, duration_s)`;
/// [`Error::Render`] if rendering fails. See [`Error::report`] for the stable codes.
pub fn preview_shot(path: &Path, options: &PreviewOptions) -> Result<ContactSheet, Error> {
    let _ = (path, options);
    todo!()
}
