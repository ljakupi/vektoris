//! The previz mesh pass: draws a [`Scene`] from a given [`View`] (`render` uses the
//! scene camera) with flat or clay shading, a depth buffer and 4× MSAA.

use vektoris_camera::View;
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{Mat3, Mat4};
use vektoris_scene::Scene;
use wgpu::util::DeviceExt;

use crate::context::GpuContext;
use crate::error::RenderError;
use crate::gpu_error::with_error_scopes;
use crate::mesh_cache::{MeshCache, Vertex};
use crate::readback::readback;

const SAMPLES: u32 = 4;
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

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

/// Per-frame constants (matches `Globals` in `previz.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    ambient: [f32; 4],
    counts: [u32; 4],
}

/// One directional light (matches `Light` in `previz.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LightData {
    direction: [f32; 4],
    color: [f32; 4],
}

/// One draw (matches `Draw` in `previz.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawData {
    world: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    color: [f32; 4],
}

/// The mesh pass renderer: pipelines and layouts, created once per [`GpuContext`].
#[derive(Debug)]
pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Renderer {
    /// Creates the pipelines for `ctx`.
    ///
    /// # Errors
    /// A [`RenderError`] if shader or pipeline creation fails.
    pub fn new(ctx: &GpuContext) -> Result<Self, RenderError> {
        let device = ctx.device();
        with_error_scopes(device, || {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("previz shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/previz.wgsl").into()),
            });
            let storage = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            };
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("previz bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    storage(1),
                    storage(2),
                ],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("previz pipeline layout"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("previz pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            });
            Self { pipeline, layout }
        })
    }

    /// Renders `scene` from `scene.camera` with aspect `width_px / height_px`.
    ///
    /// Light directions are normalised on the CPU, so only their direction matters; a zero
    /// direction contributes no light. Ambient light is unaffected.
    ///
    /// Normals use the cofactor matrix of the world transform's upper 3x3, which is finite
    /// for every transform. A node flattened to a plane keeps the plane's normal; when the
    /// transform has rank below 2 the shader falls back to +Y in world space.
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
        self.render_view(ctx, scene, &View::Perspective(scene.camera), settings)
    }

    /// Renders `scene` from `view` (its camera is ignored).
    ///
    /// An orthographic view leaves out room walls and ceilings that face the viewer
    /// (`NodeRole::is_cut_away`, the near-wall cutaway), so the room's interior is
    /// visible; a perspective view draws every node.
    ///
    /// # Errors
    /// [`RenderError::InvalidSize`] if a side is 0 or above the device limit; other
    /// [`RenderError`]s for GPU failures.
    pub fn render_view(
        &mut self,
        ctx: &GpuContext,
        scene: &Scene,
        view: &View,
        settings: &RenderSettings,
    ) -> Result<image::RgbaImage, RenderError> {
        let device = ctx.device();
        let (width_px, height_px) = (settings.width_px, settings.height_px);
        let max_px = device.limits().max_texture_dimension_2d;
        if width_px == 0 || height_px == 0 || width_px > max_px || height_px > max_px {
            return Err(RenderError::InvalidSize {
                width_px,
                height_px,
                max_px,
            });
        }
        let resolve = with_error_scopes(device, || self.record(ctx, scene, view, settings))?;
        readback(ctx, &resolve, width_px, height_px)
    }

    /// Creates the targets, records the pass and submits it; returns the resolved texture.
    fn record(
        &self,
        ctx: &GpuContext,
        scene: &Scene,
        view: &View,
        settings: &RenderSettings,
    ) -> wgpu::Texture {
        let device = ctx.device();
        let (width_px, height_px) = (settings.width_px, settings.height_px);
        let size = wgpu::Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        };
        let target = |label, format, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let msaa = target(
            "previz msaa color",
            COLOR_FORMAT,
            SAMPLES,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let depth = target(
            "previz depth",
            DEPTH_FORMAT,
            SAMPLES,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let resolve = target(
            "previz resolve",
            COLOR_FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let msaa_view = msaa.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let resolve_view = resolve.create_view(&wgpu::TextureViewDescriptor::default());

        let background = LinearRgb::from(scene.background);
        let mut items = scene.draw_list();
        if let View::Orthographic(cam) = view {
            let forward = cam.forward();
            items.retain(|item| !scene.node(item.node).role.is_cut_away(&item.world, forward));
        }
        let mut cache = MeshCache::default();
        let mut draws = Vec::with_capacity(items.len());
        for item in &items {
            cache.ensure(device, scene, item.mesh);
            let color = match settings.shading {
                Shading::Flat => scene.mesh(item.mesh).base_color(),
                Shading::Clay => LinearRgb::from(CLAY_COLOR),
            };
            draws.push(DrawData {
                world: item.world.to_cols_array_2d(),
                normal: normal_matrix(&item.world),
                color: [color.r, color.g, color.b, 1.0],
            });
        }

        let aspect = width_px as f32 / height_px as f32;
        let globals = Globals {
            view_proj: view.view_projection(aspect).to_cols_array_2d(),
            ambient: [
                scene.lights.ambient.r,
                scene.lights.ambient.g,
                scene.lights.ambient.b,
                0.0,
            ],
            counts: [
                u32::try_from(scene.lights.directional.len()).unwrap_or(u32::MAX),
                0,
                0,
                0,
            ],
        };
        let mut lights: Vec<LightData> = scene
            .lights
            .directional
            .iter()
            .map(|l| LightData {
                direction: {
                    let d = l.direction.normalize_or_zero();
                    [d.x, d.y, d.z, 0.0]
                },
                color: [
                    l.color.r * l.intensity,
                    l.color.g * l.intensity,
                    l.color.b * l.intensity,
                    0.0,
                ],
            })
            .collect();
        if lights.is_empty() {
            // Storage bindings cannot be empty; the shader loops over `counts.x` = 0.
            lights.push(<LightData as bytemuck::Zeroable>::zeroed());
        }

        let bind_group = (!draws.is_empty()).then(|| {
            let buffer = |label, contents: &[u8], usage| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
            };
            let globals_buf = buffer(
                "previz globals",
                bytemuck::bytes_of(&globals),
                wgpu::BufferUsages::UNIFORM,
            );
            let lights_buf = buffer(
                "previz lights",
                bytemuck::cast_slice(&lights),
                wgpu::BufferUsages::STORAGE,
            );
            let draws_buf = buffer(
                "previz draws",
                bytemuck::cast_slice(&draws),
                wgpu::BufferUsages::STORAGE,
            );
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("previz bind group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: globals_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: lights_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: draws_buf.as_entire_binding(),
                    },
                ],
            })
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("previz encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("previz pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(background.r),
                            g: f64::from(background.g),
                            b: f64::from(background.b),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if let Some(bind_group) = &bind_group {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                for (i, item) in items.iter().enumerate() {
                    let Some(mesh) = cache.get(item.mesh) else {
                        continue;
                    };
                    let i = u32::try_from(i).unwrap_or(u32::MAX);
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, i..i + 1);
                }
            }
        }
        ctx.queue().submit([encoder.finish()]);
        resolve
    }
}

/// Normal matrix for `world`: the cofactor matrix of its upper 3x3 (`det * inverse-transpose`),
/// padded to 4x4. Same direction as the inverse transpose after normalisation, but defined
/// for singular matrices (zero when the rank is below 2).
fn normal_matrix(world: &Mat4) -> [[f32; 4]; 4] {
    let m = Mat3::from_mat4(*world);
    let cofactor = Mat3::from_cols(
        m.y_axis.cross(m.z_axis),
        m.z_axis.cross(m.x_axis),
        m.x_axis.cross(m.y_axis),
    );
    Mat4::from_mat3(cofactor).to_cols_array_2d()
}
