//! Headless GPU context: instance, adapter, device and queue without a surface.

use crate::error::RenderError;

/// A headless wgpu device and queue, created once and reused for many renders.
#[derive(Debug)]
pub struct GpuContext {
    #[expect(dead_code, reason = "RED stub; used by the implementation")]
    instance: wgpu::Instance,
    #[expect(dead_code, reason = "RED stub; used by the implementation")]
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// Human-readable description of the GPU adapter in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterSummary {
    /// Adapter (GPU) name.
    pub name: String,
    /// Graphics backend, e.g. `"Metal"`.
    pub backend: String,
    /// Driver name and version, if the backend reports one.
    pub driver: String,
}

impl GpuContext {
    /// Creates an instance without a display handle, requests an adapter without a
    /// compatible surface and a device with default limits. Blocking.
    ///
    /// # Errors
    /// [`RenderError::NoAdapter`] if no adapter is available,
    /// [`RenderError::DeviceRequest`] if device creation fails.
    pub fn new() -> Result<Self, RenderError> {
        todo!("RED stub")
    }

    /// Summary of the adapter (name, backend, driver).
    pub fn adapter_summary(&self) -> AdapterSummary {
        todo!("RED stub")
    }

    /// The wgpu device.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The wgpu queue.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
}
