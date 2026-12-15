//! GPU error scopes shared by the renderer and the readback.

use crate::error::RenderError;

/// Runs `f` inside validation and out-of-memory error scopes and turns a captured GPU
/// error into [`RenderError::Gpu`].
pub(crate) fn with_error_scopes<T>(
    device: &wgpu::Device,
    f: impl FnOnce() -> T,
) -> Result<T, RenderError> {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let value = f();
    let memory_error = pollster::block_on(memory.pop());
    let validation_error = pollster::block_on(validation.pop());
    match validation_error.or(memory_error) {
        Some(e) => Err(RenderError::Gpu(e.to_string())),
        None => Ok(value),
    }
}
