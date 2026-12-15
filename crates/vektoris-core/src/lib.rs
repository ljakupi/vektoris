//! Shared foundations: math types (glam), units, coordinate conventions, IDs, CPU mesh and bounding-box types, and the common error type.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub use glam;

pub mod color;
pub mod geometry;
pub mod id;
pub mod mesh;
pub mod rotation;
pub mod time;
pub mod transform;

pub use transform::Transform;
