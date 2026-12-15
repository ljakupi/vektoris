//! JSON Schema export of the shot file format.
//!
//! The schema is generated from the Rust types (single source of truth) with `schemars`
//! (draft 2020-12); titles and descriptions come from the doc comments. The committed copy
//! lives in `docs/schema/shot.schema.json` and is regenerated with
//! `cargo run -p vektoris-schema --example export_schema`.

use schemars::generate::SchemaSettings;
use serde_json::Value;

/// JSON Schema (draft 2020-12) of a shot file, generated from [`crate::Shot`].
///
/// Object keys are sorted, so the output is deterministic.
pub fn shot_json_schema() -> serde_json::Value {
    let generator = SchemaSettings::draft2020_12().into_generator();
    let schema = generator.into_root_schema_for::<crate::Shot>();
    let mut value = schema.to_value();
    describe_tags(&mut value);
    value
}

/// Pretty JSON with a trailing newline, exactly as committed.
pub fn shot_json_schema_string() -> String {
    let mut text = serde_json::to_string_pretty(&shot_json_schema())
        .expect("a JSON value always serialises to a string");
    text.push('\n');
    text
}

/// Adds a description to internally-tagged variant tag properties (`{"const": ...}`),
/// which `schemars` leaves undocumented.
fn describe_tags(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Object(props)) = map.get_mut("properties") {
                for prop in props.values_mut() {
                    if let Value::Object(schema) = prop
                        && !schema.contains_key("description")
                        && let Some(Value::String(tag)) = schema.get("const")
                    {
                        let text = format!("Variant tag; always `{tag}` for this variant.");
                        schema.insert("description".to_owned(), Value::String(text));
                    }
                }
            }
            for child in map.values_mut() {
                describe_tags(child);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(describe_tags),
        _ => {}
    }
}
