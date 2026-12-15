//! Errors of the renderer.

/// Everything that can go wrong while creating the GPU context, rendering or writing images.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// No suitable GPU adapter was found.
    #[error("no suitable gpu adapter: {0}")]
    NoAdapter(String),
    /// The adapter refused to create a device.
    #[error("gpu device request failed: {0}")]
    DeviceRequest(String),
    /// A render target size is zero or exceeds the device limit.
    #[error(
        "invalid render target size {width_px}x{height_px} px (each side must be 1..={max_px} px)"
    )]
    InvalidSize {
        /// Requested width in pixels.
        width_px: u32,
        /// Requested height in pixels.
        height_px: u32,
        /// The device's maximum 2D texture dimension in pixels.
        max_px: u32,
    },
    /// Copying the rendered texture back to the CPU failed.
    #[error("texture readback failed: {0}")]
    Readback(String),
    /// The GPU reported a validation or out-of-memory error while creating resources or
    /// recording a render.
    #[error("gpu error: {0}")]
    Gpu(String),
    /// Reading or writing a file failed.
    #[error("i/o error: {0}")]
    Io(String),
    /// A contact sheet needs at least one frame.
    #[error("a contact sheet needs at least one frame")]
    NoFrames,
}
