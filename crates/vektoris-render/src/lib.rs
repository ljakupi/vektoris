//! Headless wgpu renderer: previz passes, preview stills and contact sheets, depth pass, PNG frames and optional ffmpeg encoding.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

mod context;
mod error;
mod readback;

pub use context::{AdapterSummary, GpuContext};
pub use error::RenderError;
pub use readback::{render_clear, save_png};
