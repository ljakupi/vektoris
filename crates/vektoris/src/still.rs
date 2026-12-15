//! Rendering a glTF file to a single still image.

use std::path::Path;

use image::RgbaImage;
use vektoris_camera::Camera;
use vektoris_render::Shading;

use crate::error::Error;

/// Options for [`render_gltf_still`].
#[derive(Debug, Clone, PartialEq)]
pub struct StillOptions {
    /// Image width in pixels (≥ 1).
    pub width_px: u32,
    /// Image height in pixels (≥ 1).
    pub height_px: u32,
    /// Shading mode.
    pub shading: Shading,
    /// Camera to render from; `None` frames the whole model automatically from the
    /// front-right-above direction `(1.0, 0.6, 1.4)` with margin 1.15 and the default lens.
    pub camera: Option<Camera>,
}

impl Default for StillOptions {
    /// 640×360 px, flat shading, automatic camera.
    fn default() -> Self {
        todo!("#10: 640x360, Shading::Flat, camera None")
    }
}

/// Imports the glTF file at `path`, places it at the origin and renders one still.
///
/// # Errors
/// [`Error::Import`] if the file cannot be read or parsed; [`Error::Scene`],
/// [`Error::Camera`] or [`Error::Render`] if building the scene, framing the camera or
/// rendering fails.
pub fn render_gltf_still(path: &Path, options: &StillOptions) -> Result<RgbaImage, Error> {
    let _ = (path, options);
    todo!("#10: import, add_model, auto camera, render")
}
