//! Rendering a glTF file to a single still image.

use std::path::Path;

use image::RgbaImage;
use vektoris_assets::gltf_import::import_gltf;
use vektoris_camera::{Camera, CameraError, Lens};
use vektoris_core::Transform;
use vektoris_core::glam::Vec3;
use vektoris_render::{GpuContext, RenderError, RenderSettings, Renderer, Shading};
use vektoris_scene::Scene;

use crate::error::Error;

/// Direction from the model towards the automatic camera (front-right-above).
const AUTO_DIRECTION: [f32; 3] = [1.0, 0.6, 1.4];
/// Margin factor of the automatic camera framing.
const AUTO_MARGIN: f32 = 1.15;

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
        Self {
            width_px: 640,
            height_px: 360,
            shading: Shading::Flat,
            camera: None,
        }
    }
}

/// Fails like `Renderer::render` if a side is 0 or above the device limit.
fn check_size(ctx: &GpuContext, width_px: u32, height_px: u32) -> Result<(), RenderError> {
    let max_px = ctx.device().limits().max_texture_dimension_2d;
    if width_px == 0 || height_px == 0 || width_px > max_px || height_px > max_px {
        return Err(RenderError::InvalidSize {
            width_px,
            height_px,
            max_px,
        });
    }
    Ok(())
}

/// Imports the glTF file at `path`, places it at the origin and renders one still.
///
/// Steps run in this order: import, GPU context, output size check, camera, scene, render.
///
/// # Errors
/// [`Error::Import`] if the file cannot be read or parsed.
///
/// [`Error::Render`] with [`RenderError::InvalidSize`] if a side is 0 or above the device
/// limit; this is checked before the camera is framed, so it applies with or without
/// `camera`.
///
/// [`Error::Camera`] with [`CameraError::DegenerateLookAt`] if `camera` is `None` and the
/// model has no meshes or zero-size bounds: a model without meshes, or with zero-size
/// bounds, cannot be framed automatically — pass [`StillOptions::camera`].
///
/// [`Error::Scene`] or other [`Error::Camera`] / [`Error::Render`] variants if building
/// the scene, the lens or rendering fails.
pub fn render_gltf_still(path: &Path, options: &StillOptions) -> Result<RgbaImage, Error> {
    let model = import_gltf(path)?;
    let ctx = GpuContext::new()?;
    check_size(&ctx, options.width_px, options.height_px)?;
    let camera = match options.camera {
        Some(camera) => camera,
        None => {
            let bounds = model.bounds().ok_or(CameraError::DegenerateLookAt)?;
            let aspect = options.width_px as f32 / options.height_px as f32;
            Camera::fit_to_bounds(
                &bounds,
                Vec3::new(AUTO_DIRECTION[0], AUTO_DIRECTION[1], AUTO_DIRECTION[2]),
                Lens::default(),
                aspect,
                AUTO_MARGIN,
            )?
        }
    };
    let mut scene = Scene::new(camera);
    scene.add_model(&model, "model", None, Transform::IDENTITY)?;
    let mut renderer = Renderer::new(&ctx)?;
    let settings = RenderSettings {
        width_px: options.width_px,
        height_px: options.height_px,
        shading: options.shading,
    };
    Ok(renderer.render(&ctx, &scene, &settings)?)
}
