//! Headless GPU context: instance, adapter, device and queue without a surface.

use crate::error::RenderError;

/// A headless wgpu device and queue, created once and reused for many renders.
#[derive(Debug)]
pub struct GpuContext {
    // Kept alive for the lifetime of the device.
    _instance: wgpu::Instance,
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
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vektoris device"),
            ..Default::default()
        }))
        .map_err(|e| RenderError::DeviceRequest(e.to_string()))?;
        Ok(Self {
            _instance: instance,
            adapter,
            device,
            queue,
        })
    }

    /// Summary of the adapter (name, backend, driver).
    pub fn adapter_summary(&self) -> AdapterSummary {
        let info = self.adapter.get_info();
        let driver = if info.driver_info.is_empty() {
            info.driver
        } else {
            format!("{} {}", info.driver, info.driver_info)
        };
        AdapterSummary {
            name: info.name,
            backend: format!("{:?}", info.backend),
            driver,
        }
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
