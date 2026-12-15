//! Previewing a shot: camera panels at chosen times plus a plan and an elevation,
//! composed into one contact sheet.

use std::path::{Path, PathBuf};

use vektoris_render::{
    ContactSheet, ContactSheetOptions, GpuContext, Renderer, Shading, SheetFrame,
    render_contact_sheet,
};

use crate::error::Error;
use crate::shot::build_shot;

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
        Self {
            times_s: vec![0.0],
            cell_width_px: 480,
            shading: Shading::Flat,
            labels: true,
            catalog: None,
        }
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
    let (shot, built, _catalog) = build_shot(path, options.catalog.as_deref())?;
    let data = shot.shot();
    let duration_s = data.duration_s;
    if options.times_s.is_empty() {
        return Err(Error::InvalidTime {
            time_s: f64::NAN,
            duration_s,
        });
    }
    if let Some(&time_s) = options
        .times_s
        .iter()
        .find(|t| !(t.is_finite() && **t >= 0.0 && **t < duration_s))
    {
        return Err(Error::InvalidTime { time_s, duration_s });
    }
    let frames: Vec<SheetFrame<'_>> = options
        .times_s
        .iter()
        .map(|&time_s| SheetFrame {
            time_s,
            scene: &built.scene,
        })
        .collect();
    let ctx = GpuContext::new()?;
    let mut renderer = Renderer::new(&ctx)?;
    let sheet_options = ContactSheetOptions {
        cell_width_px: options.cell_width_px,
        shading: options.shading,
        labels: options.labels,
    };
    #[expect(clippy::cast_precision_loss, reason = "pixel sizes are far below 2^24")]
    let aspect = data.output.width_px as f32 / data.output.height_px as f32;
    Ok(render_contact_sheet(
        &mut renderer,
        &ctx,
        &frames,
        &built.objects,
        aspect,
        &sheet_options,
    )?)
}
