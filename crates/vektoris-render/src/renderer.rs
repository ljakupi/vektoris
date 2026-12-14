//! The previz mesh pass: draws a [`Scene`] from its camera with flat or clay shading,
//! a depth buffer and 4× MSAA.

use vektoris_core::color::Srgb8;
use vektoris_scene::Scene;

use crate::context::GpuContext;
use crate::error::RenderError;

/// How meshes are coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shading {
    /// Each mesh in its own base colour, lit with face normals.
    Flat,
    /// Every mesh in the neutral [`CLAY_COLOR`], lit with face normals.
    Clay,
}

/// The neutral clay colour used by [`Shading::Clay`] for every mesh (sRGB `#b9b2a6`).
pub const CLAY_COLOR: Srgb8 = Srgb8 {
    r: 0xb9,
    g: 0xb2,
    b: 0xa6,
};

/// Output size and shading of one render.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSettings {
    /// Image width in pixels (≥ 1).
    pub width_px: u32,
    /// Image height in pixels (≥ 1).
    pub height_px: u32,
    /// Shading mode.
    pub shading: Shading,
}

/// The mesh pass renderer: pipelines and layouts, created once per [`GpuContext`].
#[derive(Debug)]
pub struct Renderer {
    _private: (),
}

impl Renderer {
    /// Creates the pipelines for `ctx`.
    ///
    /// # Errors
    /// A [`RenderError`] if shader or pipeline creation fails.
    pub fn new(ctx: &GpuContext) -> Result<Self, RenderError> {
        let _ = ctx;
        todo!("issue #8: create pipelines")
    }

    /// Renders `scene` from `scene.camera` with aspect `width_px / height_px`.
    ///
    /// # Errors
    /// [`RenderError::InvalidSize`] if a side is 0 or above the device limit; other
    /// [`RenderError`]s for GPU failures.
    pub fn render(
        &mut self,
        ctx: &GpuContext,
        scene: &Scene,
        settings: &RenderSettings,
    ) -> Result<image::RgbaImage, RenderError> {
        let _ = (&self._private, ctx, scene, settings);
        todo!("issue #8: render the mesh pass")
    }
}
