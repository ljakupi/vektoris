//! Offscreen clear render, texture-to-CPU readback and PNG output.

use std::path::Path;

use vektoris_core::color::Srgb8;

use crate::context::GpuContext;
use crate::error::RenderError;

/// Renders an `Rgba8UnormSrgb` target of the given size cleared to `color` and reads it
/// back as an sRGB image.
///
/// # Errors
/// [`RenderError::InvalidSize`] if a side is 0 or above the device's
/// `max_texture_dimension_2d`; [`RenderError::Readback`] if the copy or mapping fails.
pub fn render_clear(
    ctx: &GpuContext,
    width_px: u32,
    height_px: u32,
    color: Srgb8,
) -> Result<image::RgbaImage, RenderError> {
    let _ = (ctx, width_px, height_px, color);
    todo!("RED stub")
}

/// Writes `image` as a PNG file at `path`.
///
/// # Errors
/// [`RenderError::Io`] if the file cannot be created or written.
pub fn save_png(image: &image::RgbaImage, path: &Path) -> Result<(), RenderError> {
    let _ = (image, path);
    todo!("RED stub")
}
