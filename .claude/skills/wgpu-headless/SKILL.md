---
name: wgpu-headless
description: Patterns and verified API facts for headless (offscreen) rendering with wgpu 31 in vektoris-render — device creation without a surface, offscreen targets, texture readback with row padding, sRGB, depth, MSAA, WGSL pipelines, determinism and GPU testing. Use when writing or reviewing any GPU code.
---

# Headless wgpu 31 in Vektoris

wgpu changes its API between major versions. **Check the actual 31.0.1 API** before
writing code: the source is in `~/.cargo/registry/src/*/wgpu-31.0.1/` (and
`wgpu-types-31.0.1/`), or run `cargo doc -p wgpu --no-deps` and read
`target/doc/wgpu/`, or fetch `https://docs.rs/wgpu/31.0.1/wgpu/`. Do not trust memory of
older versions (e.g. `request_adapter` used to return `Option`, `request_device` used to
take a trace path).

## Verified facts (docs.rs, wgpu 31.0.1)
- `Instance::new(InstanceDescriptor) -> Instance`; build the descriptor with
  `InstanceDescriptor::new_without_display_handle()` (no `Default`).
- `instance.request_adapter(&RequestAdapterOptions { power_preference, force_fallback_adapter, compatible_surface: None, .. })`
  → `Future<Output = Result<Adapter, RequestAdapterError>>`.
- `adapter.request_device(&DeviceDescriptor { label, required_features, required_limits, default_queue, experimental_features, memory_hints, trace })`
  → `Future<Output = Result<(Device, Queue), RequestDeviceError>>` (single argument).
- `device.poll(PollType::Wait { submission_index: None, timeout: None }) -> Result<PollStatus, PollError>`;
  there is no `wait_indefinitely`.
- `Buffer::map_async(mode, bounds, callback)`, `BufferSlice::map_async(mode, callback)`;
  the callback runs only after `device.poll`/`queue.submit`. `get_mapped_range` returns a
  `Result<BufferView, MapRangeError>`; `unmap()` is on `Buffer`; drop views before unmapping.
- `encoder.copy_texture_to_buffer(TexelCopyTextureInfo { texture, mip_level, origin, aspect }, TexelCopyBufferInfo { buffer, layout: TexelCopyBufferLayout { offset, bytes_per_row: Some(padded), rows_per_image: Some(h) } }, Extent3d { .. })`.
- `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT == 256`: pad `bytes_per_row` to a multiple of 256
  and strip the padding per row when building the image.
- `RenderPassColorAttachment { view, depth_slice: None, resolve_target, ops }`;
  `RenderPassDescriptor { .., multiview_mask: None }` (implements `Default`);
  `RenderPipelineDescriptor { .., multiview_mask: None, cache: None }`;
  `VertexState`/`FragmentState` have `entry_point: Option<&str>` and `compilation_options`.
- `device.create_shader_module(ShaderModuleDescriptor { label, source: ShaderSource::Wgsl(..) })`
  takes the descriptor by value.

## Patterns
- **Blocking API:** wrap futures with `pollster::block_on`; the library API is synchronous.
- **One context, many renders:** create `GpuContext` once (adapter/device creation is the
  slow part); tests may create one per test, but production code reuses it.
- **Colour:** render into `Rgba8UnormSrgb`; shaders output linear colour; clear colours
  are linear (convert from `Srgb8` with `vektoris_core::color`). Readback bytes are sRGB.
- **Depth:** `Depth32Float`, compare `Less`, clear to 1.0 (`perspective_rh` maps near→0, far→1).
- **MSAA:** 4× colour + depth attachments with `sample_count: 4`, resolve into the
  single-sample target that is copied out.
- **Uniforms:** `bytemuck::{Pod, Zeroable}` `#[repr(C)]` structs; respect WGSL alignment
  (`vec3<f32>` occupies 16 bytes in uniform buffers — prefer `vec4`). Per-draw data via
  dynamic-offset uniform buffers (`min_uniform_buffer_offset_alignment`) or a storage
  buffer indexed by instance.
- **Errors:** capture validation errors around pipeline and resource creation with
  device error scopes (`push_error_scope` / `pop_error_scope`; **not yet verified for 31**
  — check their exact signatures in the 31.0.1 source first) and turn them into
  `RenderError` instead of relying on the default uncaptured-error panic.
- **Determinism:** fixed draw order (the scene's draw list), no timestamps, no random
  sampling; identical inputs produce byte-identical images on the same machine.
- **Shaders:** WGSL files in `crates/vektoris-render/src/shaders/`, included with
  `include_str!`; naga validates them at pipeline creation — add a test that creates
  every pipeline so shader errors fail fast.

## Testing GPU code
- Prove behaviour analytically first (pixel probes away from edges, silhouette bounds vs
  `Camera::project`, coverage counts); golden images are the regression layer
  (golden-testing skill).
- Probe pixels at least 2–3 px from silhouette edges (MSAA blends edges).
- Read candidates yourself: the Read tool displays PNG files.
