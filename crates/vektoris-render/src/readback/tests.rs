//! Readback error handling (issue #77, AC1). Needs a GPU (development machine, Metal).

use super::readback;
use crate::context::GpuContext;
use crate::error::RenderError;

// AC1: `readback` on a texture created without `COPY_SRC` usage returns
// `Err(RenderError::Gpu(_))` instead of reaching wgpu's uncaptured-error handler (whose
// default panics).
#[test]
fn ac1_readback_without_copy_src_returns_gpu_error() {
    let ctx = GpuContext::new().expect("headless GPU context on the development machine");
    let (width_px, height_px) = (16, 8);
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("no copy_src target"),
        size: wgpu::Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        // Deliberately no COPY_SRC: copying out of this texture is a validation error.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let result = readback(&ctx, &texture, width_px, height_px);
    match result {
        Err(RenderError::Gpu(message)) => {
            assert!(
                !message.is_empty(),
                "the gpu error should carry wgpu's message"
            );
        }
        other => panic!("expected Err(RenderError::Gpu(_)), got {other:?}"),
    }
}
