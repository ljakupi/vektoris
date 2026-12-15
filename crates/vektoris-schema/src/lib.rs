//! Shot and sequence file types: serde (JSON and RON) parsing, type-level validation, and JSON Schema export.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.
//!
//! All types are plain data (arrays, strings, enums); conversion to `glam` types happens
//! in `vektoris-scene`. Semantic checks (IDs, fps, duration, colours, references) are done by [`validate()`].

pub mod asset_ref;
pub mod camera;
pub mod error;
pub mod json_schema;
pub mod lighting;
pub mod parse;
pub mod set;
pub mod shot;
pub mod valid_shot;
pub mod validate;

pub use asset_ref::AssetRef;
pub use camera::{CameraSpec, LookAt};
pub use error::{Format, SchemaError};
pub use json_schema::{shot_json_schema, shot_json_schema_string};
pub use lighting::{AmbientSpec, LightSpec, LightingSpec};
pub use parse::{parse_json, parse_path, parse_ron};
pub use set::{CastEntry, GeneratorKind, Opening, OpeningKind, PrimitiveKind, SetEntry, Wall};
pub use shot::{Output, Shot};
pub use valid_shot::ValidShot;
pub use validate::{LoadError, SchemaIssue, load_json, load_path, load_ron, validate};
