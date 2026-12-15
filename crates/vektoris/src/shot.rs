//! Loading shot files and rendering a still from a shot.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use vektoris_assets::catalog::Catalog;
use vektoris_render::{GpuContext, RenderSettings, Renderer, Shading};
use vektoris_scene::{BuiltScene, build_scene};
use vektoris_schema::ValidShot;

use crate::error::Error;

/// Reads, parses and validates the `.json` or `.ron` shot file at `path`.
///
/// # Errors
/// [`Error::Schema`] if the file cannot be read or parsed, [`Error::Invalid`] with every
/// schema issue if it violates semantic rules.
pub fn load_shot(path: &Path) -> Result<ValidShot, Error> {
    Ok(vektoris_schema::load_path(path)?)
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
        Self {
            time_s: 0.0,
            shading: Shading::Flat,
            catalog: None,
        }
    }
}

/// Loads the shot at `path`, builds its scene and renders one still at the shot's output
/// size.
///
/// # Errors
/// [`Error::Schema`] or [`Error::Invalid`] if the shot cannot be loaded;
/// [`Error::Catalog`] if the catalog cannot be loaded; [`Error::AssetsMissing`] or
/// [`Error::Build`] if the scene cannot be built; [`Error::InvalidTime`] if
/// `options.time_s` is not finite or outside `[0, duration_s)`; [`Error::Render`] if
/// rendering fails. See [`Error::report`] for the stable codes.
pub fn render_shot_still(path: &Path, options: &ShotStillOptions) -> Result<RgbaImage, Error> {
    let (shot, built, _catalog) = build_shot(path, options.catalog.as_deref())?;
    let data = shot.shot();
    let duration_s = data.duration_s;
    if !(options.time_s.is_finite() && options.time_s >= 0.0 && options.time_s < duration_s) {
        return Err(Error::InvalidTime {
            time_s: options.time_s,
            duration_s,
        });
    }
    let ctx = GpuContext::new()?;
    let mut renderer = Renderer::new(&ctx)?;
    let settings = RenderSettings {
        width_px: data.output.width_px,
        height_px: data.output.height_px,
        shading: options.shading,
    };
    Ok(renderer.render(&ctx, &built.scene, &settings)?)
}

/// Loads the shot at `path`, loads the catalog (`catalog_dir`, or the bundled one) and
/// builds the shot's scene; `file:` assets resolve relative to the shot's directory.
///
/// Returns the catalog used for the build so callers read the same index. Shared by
/// [`render_shot_still`] and the validation entry point.
pub(crate) fn build_shot(
    path: &Path,
    catalog_dir: Option<&Path>,
) -> Result<(ValidShot, BuiltScene, Catalog), Error> {
    let shot = load_shot(path)?;
    let catalog = match catalog_dir {
        Some(dir) => Catalog::load(dir),
        None => Catalog::bundled(),
    }
    .map_err(Error::Catalog)?;
    let shot_dir = path.parent().unwrap_or_else(|| Path::new(""));
    let built = build_scene(&shot, &catalog, shot_dir)?;
    Ok((shot, built, catalog))
}
