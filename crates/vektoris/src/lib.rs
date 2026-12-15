//! Public facade of Vektoris: re-exports the stable API of the library crates.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

mod error;
mod still;

pub use error::Error;
pub use image::RgbaImage;
pub use still::{StillOptions, render_gltf_still};
pub use vektoris_render::{RenderSettings, Shading};
