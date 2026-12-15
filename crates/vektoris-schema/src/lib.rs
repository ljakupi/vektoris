//! Shot and sequence file types: serde (JSON and RON) parsing, type-level validation, and JSON Schema export.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.
//!
//! All types are plain data (arrays, strings, enums); conversion to `glam` types happens
//! in `vektoris-scene`. Semantic checks (IDs, fps, duration, colours) are not done here.

pub mod asset_ref;
pub mod error;
pub mod parse;
pub mod set;
pub mod shot;

pub use asset_ref::AssetRef;
pub use error::{Format, SchemaError};
pub use parse::{parse_json, parse_path, parse_ron};
pub use set::{CastEntry, GeneratorKind, Opening, OpeningKind, PrimitiveKind, SetEntry, Wall};
pub use shot::{Output, Shot};
