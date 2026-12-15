//! JSON Schema export of the shot file format.
//!
//! The schema is generated from the Rust types (single source of truth) with `schemars`
//! (draft 2020-12); titles and descriptions come from the doc comments. The committed copy
//! lives in `docs/schema/shot.schema.json` and is regenerated with
//! `cargo run -p vektoris-schema --example export_schema`.

/// JSON Schema (draft 2020-12) of a shot file, generated from [`crate::Shot`].
///
/// Object keys are sorted, so the output is deterministic.
pub fn shot_json_schema() -> serde_json::Value {
    todo!("issue #14: generate the shot JSON Schema")
}

/// Pretty JSON with a trailing newline, exactly as committed.
pub fn shot_json_schema_string() -> String {
    todo!("issue #14: pretty-print the shot JSON Schema")
}
