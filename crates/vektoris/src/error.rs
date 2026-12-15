//! The unified error type of the facade.

use vektoris_assets::gltf_import::ImportError;
use vektoris_camera::CameraError;
use vektoris_render::RenderError;
use vektoris_scene::SceneError;

/// Everything that can go wrong in a facade call.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Importing a glTF file failed (missing file, invalid glTF, unsupported data).
    #[error(transparent)]
    Import(#[from] ImportError),
    /// Building the scene failed.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// Creating the camera failed (invalid lens, degenerate framing).
    #[error(transparent)]
    Camera(#[from] CameraError),
    /// Rendering failed (no GPU, invalid size, GPU error).
    #[error(transparent)]
    Render(#[from] RenderError),
}
