//! Physical lens model (focal length, sensor, aperture), view and projection, camera moves and framing helpers.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod camera;
pub mod lens;
pub mod ortho;
pub mod view;

pub use camera::{Camera, CameraError, Projection};
pub use lens::Lens;
pub use ortho::{MIN_HALF_HEIGHT_M, OrthoCamera};
pub use view::View;
