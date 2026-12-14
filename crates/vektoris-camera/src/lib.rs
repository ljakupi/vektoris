//! Physical lens model (focal length, sensor, aperture), view and projection, camera moves and framing helpers.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod camera;
pub mod lens;

pub use camera::{Camera, CameraError, Projection};
pub use lens::Lens;
