//! Offscreen clear render, texture-to-CPU readback and PNG output.

use std::path::Path;

use vektoris_core::color::{LinearRgb, Srgb8};

use crate::context::GpuContext;
use crate::error::RenderError;
use crate::gpu_error::with_error_scopes;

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
    let max_px = ctx.device().limits().max_texture_dimension_2d;
    if width_px == 0 || height_px == 0 || width_px > max_px || height_px > max_px {
        return Err(RenderError::InvalidSize {
            width_px,
            height_px,
            max_px,
        });
    }
    let device = ctx.device();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("clear target"),
        size: wgpu::Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let linear = LinearRgb::from(color);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("clear encoder"),
    });
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(linear.r),
                        g: f64::from(linear.g),
                        b: f64::from(linear.b),
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
    ctx.queue().submit([encoder.finish()]);
    readback(ctx, &texture, width_px, height_px)
}

/// Copies an `Rgba8UnormSrgb` (or `Rgba8Unorm`) texture with `COPY_SRC` usage into a CPU
/// image, stripping wgpu's 256-byte row padding.
pub(crate) fn readback(
    ctx: &GpuContext,
    texture: &wgpu::Texture,
    width_px: u32,
    height_px: u32,
) -> Result<image::RgbaImage, RenderError> {
    let device = ctx.device();
    let unpadded = u64::from(width_px) * 4;
    let align = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let padded = unpadded.div_ceil(align) * align;
    let padded_u32 = u32::try_from(padded)
        .map_err(|_| RenderError::Readback("row size exceeds u32".to_owned()))?;
    let buffer_size = padded * u64::from(height_px);
    let max_buffer = device.limits().max_buffer_size;
    if buffer_size > max_buffer {
        return Err(RenderError::Readback(format!(
            "readback buffer of {buffer_size} bytes exceeds the device limit of {max_buffer} bytes"
        )));
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback buffer"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    with_error_scopes(device, || -> Result<(), RenderError> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback encoder"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_u32),
                    rows_per_image: Some(height_px),
                },
            },
            wgpu::Extent3d {
                width: width_px,
                height: height_px,
                depth_or_array_layers: 1,
            },
        );
        ctx.queue().submit([encoder.finish()]);

        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            // The receiver outlives the poll below; a send failure cannot be acted on here.
            let _ = tx.send(r);
        });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        rx.recv()
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        Ok(())
    })??;

    let pixels = {
        let view = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let row_len = usize::try_from(unpadded)
            .map_err(|_| RenderError::Readback("row size exceeds usize".to_owned()))?;
        let stride = usize::try_from(padded)
            .map_err(|_| RenderError::Readback("row size exceeds usize".to_owned()))?;
        let mut out = Vec::with_capacity(row_len * height_px as usize);
        for row in view.chunks_exact(stride) {
            out.extend_from_slice(&row[..row_len]);
        }
        out
    };
    buffer.unmap();
    image::RgbaImage::from_raw(width_px, height_px, pixels)
        .ok_or_else(|| RenderError::Readback("pixel buffer size mismatch".to_owned()))
}

/// Writes `image` as a PNG file at `path`.
///
/// # Errors
/// [`RenderError::Io`] if the file cannot be created or written.
pub fn save_png(image: &image::RgbaImage, path: &Path) -> Result<(), RenderError> {
    image
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| RenderError::Io(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests;
