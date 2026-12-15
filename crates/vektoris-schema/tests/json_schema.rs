//! Integration tests for the JSON Schema export (issue #14, acceptance criteria 1-5).
//!
//! Expected values come from the issue and from the `Shot` type as documented in
//! `docs/agent-guide.md` and `docs/conventions.md`, never from running the generator.
//!
//! Schema walking (AC2, AC3, AC5): every subschema reachable through `$defs`,
//! `properties`, `items`, `prefixItems`, `additionalProperties` (when it is a schema),
//! `anyOf`, `oneOf`, `allOf`, `not`, `if`/`then`/`else` is visited. `$ref` values of the
//! form `#/$defs/<Name>` are resolved against the root schema with a JSON pointer.
//!
//! Unit wording (AC3), matched as whole lowercase words of the description:
//! `_m` → "metre(s)"/"meter(s)", `_s` → "second(s)", `_deg` → "degree(s)"/"deg",
//! `_mm` → "millimetre(s)"/"millimeter(s)"/"mm", `_px` → "pixel(s)"/"px".

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use vektoris_schema::{parse_json, parse_ron, shot_json_schema, shot_json_schema_string};

const EXPORT_COMMAND: &str = "cargo run -p vektoris-schema --example export_schema";

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn workspace_root() -> PathBuf {
    crate_dir()
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            panic!(
                "cannot find the workspace root above {}",
                crate_dir().display()
            )
        })
}

fn fixture(name: &str) -> String {
    let path = crate_dir().join("tests").join("fixtures").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read fixture {}: {e}", path.display()))
}

// ---------------------------------------------------------------------------------------
// Schema walking helpers
// ---------------------------------------------------------------------------------------

/// Calls `visit(path, schema)` for `schema` and every subschema reachable from it
/// (without following `$ref`; the targets are visited through `$defs`).
fn walk_schemas<'a>(path: &str, schema: &'a Value, visit: &mut dyn FnMut(&str, &'a Value)) {
    let Some(object) = schema.as_object() else {
        return;
    };
    visit(path, schema);
    for key in ["$defs", "definitions", "properties", "patternProperties"] {
        if let Some(Value::Object(map)) = object.get(key) {
            for (name, sub) in map {
                walk_schemas(&format!("{path}/{key}/{name}"), sub, visit);
            }
        }
    }
    for key in [
        "items",
        "additionalProperties",
        "not",
        "if",
        "then",
        "else",
        "contains",
    ] {
        if let Some(sub) = object.get(key) {
            walk_schemas(&format!("{path}/{key}"), sub, visit);
        }
    }
    for key in ["prefixItems", "anyOf", "oneOf", "allOf"] {
        if let Some(Value::Array(subs)) = object.get(key) {
            for (index, sub) in subs.iter().enumerate() {
                walk_schemas(&format!("{path}/{key}/{index}"), sub, visit);
            }
        }
    }
}

/// The schema's `type` keyword as a set of type names (empty if absent).
fn schema_types(schema: &Map<String, Value>) -> BTreeSet<&str> {
    match schema.get("type") {
        Some(Value::String(name)) => BTreeSet::from([name.as_str()]),
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => BTreeSet::new(),
    }
}

/// True if the subschema describes an object with named properties.
fn is_object_schema(schema: &Map<String, Value>) -> bool {
    schema_types(schema).contains("object") || schema.contains_key("properties")
}

/// All `(path, property name, property schema)` triples in the schema.
fn all_properties(root: &Value) -> Vec<(String, String, Value)> {
    let mut found = Vec::new();
    walk_schemas("#", root, &mut |path, schema| {
        if let Some(Value::Object(properties)) = schema.get("properties") {
            for (name, sub) in properties {
                found.push((path.to_owned(), name.clone(), sub.clone()));
            }
        }
    });
    found
}

// ---------------------------------------------------------------------------------------
// Minimal structural check (AC5): required fields present, no unknown properties.
// Also checks `type`, `const`, `enum`, `minItems`/`maxItems` so that `anyOf`/`oneOf`
// branches (untagged `LookAt`, tagged `LightSpec`, `Option` = `null`) can be told apart.
// `pattern`, `format`, `minimum` and other value constraints are not checked.
// ---------------------------------------------------------------------------------------

fn resolve_ref<'a>(root: &'a Value, reference: &str) -> &'a Value {
    let pointer = reference
        .strip_prefix('#')
        .unwrap_or_else(|| panic!("only local `$ref`s are supported, got `{reference}`"));
    root.pointer(pointer)
        .unwrap_or_else(|| panic!("`$ref` `{reference}` does not resolve in the schema"))
}

fn type_matches(name: &str, value: &Value) -> bool {
    match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value.as_f64().is_some_and(|number| number.fract() == 0.0)
        }
        other => panic!("unknown JSON Schema type `{other}`"),
    }
}

/// Returns the structural errors of `value` against `schema` (empty = accepted).
fn check(root: &Value, schema: &Value, value: &Value, path: &str) -> Vec<String> {
    let schema = match schema {
        Value::Bool(true) => return Vec::new(),
        Value::Bool(false) => return vec![format!("{path}: rejected by `false` schema")],
        Value::Object(map) => map,
        other => panic!("{path}: schema is not an object or boolean: {other}"),
    };
    let mut errors = Vec::new();

    if let Some(Value::String(reference)) = schema.get("$ref") {
        errors.extend(check(root, resolve_ref(root, reference), value, path));
    }

    let types = schema_types(schema);
    if !types.is_empty() && !types.iter().any(|name| type_matches(name, value)) {
        errors.push(format!("{path}: expected type {types:?}, got {value}"));
        return errors;
    }
    if let Some(expected) = schema.get("const")
        && expected != value
    {
        errors.push(format!("{path}: expected const {expected}, got {value}"));
    }
    if let Some(Value::Array(allowed)) = schema.get("enum")
        && !allowed.contains(value)
    {
        errors.push(format!("{path}: {value} is not one of {allowed:?}"));
    }

    if let Value::Object(object) = value {
        if let Some(Value::Array(required)) = schema.get("required") {
            for name in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(name) {
                    errors.push(format!("{path}: missing required property `{name}`"));
                }
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        for (name, field) in object {
            let field_path = format!("{path}.{name}");
            match properties.and_then(|props| props.get(name)) {
                Some(sub) => errors.extend(check(root, sub, field, &field_path)),
                None => match schema.get("additionalProperties") {
                    Some(Value::Bool(false)) => {
                        errors.push(format!("{path}: unknown property `{name}`"));
                    }
                    Some(sub @ Value::Object(_)) => {
                        errors.extend(check(root, sub, field, &field_path));
                    }
                    _ => {}
                },
            }
        }
    }

    if let Value::Array(items) = value {
        if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
            && (items.len() as u64) < min
        {
            errors.push(format!(
                "{path}: {} items, at least {min} expected",
                items.len()
            ));
        }
        if let Some(max) = schema.get("maxItems").and_then(Value::as_u64)
            && (items.len() as u64) > max
        {
            errors.push(format!(
                "{path}: {} items, at most {max} expected",
                items.len()
            ));
        }
        let prefix = schema
            .get("prefixItems")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for (index, item) in items.iter().enumerate() {
            let item_path = format!("{path}[{index}]");
            if let Some(sub) = prefix.get(index) {
                errors.extend(check(root, sub, item, &item_path));
            } else if let Some(sub) = schema.get("items") {
                errors.extend(check(root, sub, item, &item_path));
            }
        }
    }

    if let Some(Value::Array(branches)) = schema.get("allOf") {
        for branch in branches {
            errors.extend(check(root, branch, value, path));
        }
    }
    if let Some(Value::Array(branches)) = schema.get("anyOf")
        && !branches
            .iter()
            .any(|branch| check(root, branch, value, path).is_empty())
    {
        errors.push(format!("{path}: no `anyOf` branch accepts {value}"));
    }
    if let Some(Value::Array(branches)) = schema.get("oneOf") {
        let matching = branches
            .iter()
            .filter(|branch| check(root, branch, value, path).is_empty())
            .count();
        if matching != 1 {
            errors.push(format!(
                "{path}: {matching} `oneOf` branches accept {value}, exactly 1 expected"
            ));
        }
    }
    errors
}

fn structural_errors(document: &Value) -> Vec<String> {
    let schema = shot_json_schema();
    check(&schema, &schema, document, "$")
}

// ---------------------------------------------------------------------------------------
// AC1: top-level properties and required fields
// ---------------------------------------------------------------------------------------

// AC1: the schema's top-level `properties` are exactly the fields of `Shot`.
#[test]
fn top_level_properties_are_the_shot_fields() {
    let schema = shot_json_schema();
    let properties: BTreeSet<&str> = schema["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("top-level `properties` missing: {schema}"))
        .keys()
        .map(String::as_str)
        .collect();
    let expected = BTreeSet::from([
        "format_version",
        "shot",
        "duration_s",
        "fps",
        "output",
        "set",
        "cast",
        "camera",
        "require_in_frame",
        "lighting",
        "background",
    ]);
    assert_eq!(properties, expected);
    assert_eq!(
        schema["type"],
        json!("object"),
        "the root must be an object schema"
    );
}

// AC1: `required` lists exactly `shot`, `duration_s`, `fps`, `camera` (fields with a serde
// default or of type `Option` are not required).
#[test]
fn top_level_required_is_exactly_shot_duration_fps_camera() {
    let schema = shot_json_schema();
    let required: BTreeSet<&str> = schema["required"]
        .as_array()
        .unwrap_or_else(|| panic!("top-level `required` missing: {schema}"))
        .iter()
        .map(|name| {
            name.as_str()
                .unwrap_or_else(|| panic!("non-string entry in `required`: {name}"))
        })
        .collect();
    assert_eq!(
        required,
        BTreeSet::from(["shot", "duration_s", "fps", "camera"])
    );
    let count = schema["required"].as_array().map_or(0, Vec::len);
    assert_eq!(count, 4, "`required` must not list a field twice");
}

// Scope: the schema is generated explicitly for draft 2020-12.
#[test]
fn schema_declares_draft_2020_12() {
    let schema = shot_json_schema();
    assert_eq!(
        schema["$schema"],
        json!("https://json-schema.org/draft/2020-12/schema")
    );
}

// ---------------------------------------------------------------------------------------
// AC2: additionalProperties: false everywhere
// ---------------------------------------------------------------------------------------

// AC2: every object schema (the root, every struct in `$defs`, every variant of the
// internally tagged `LightSpec`) has `additionalProperties: false`.
#[test]
fn every_object_schema_denies_additional_properties() {
    let schema = shot_json_schema();
    let mut object_schemas = Vec::new();
    let mut offenders = Vec::new();
    walk_schemas("#", &schema, &mut |path, sub| {
        let Some(map) = sub.as_object() else { return };
        if is_object_schema(map) {
            object_schemas.push(path.to_owned());
            if map.get("additionalProperties") != Some(&Value::Bool(false)) {
                offenders.push(path.to_owned());
            }
        }
    });
    assert!(
        offenders.is_empty(),
        "object schemas without `additionalProperties: false`: {offenders:?}"
    );
    // Shot, Output, SetEntry, CastEntry, Opening, CameraSpec, LightingSpec, AmbientSpec and
    // the `directional` variant of LightSpec are objects: the walk must have reached them.
    assert!(
        object_schemas.len() >= 9,
        "expected at least 9 object schemas, found {}: {object_schemas:?}",
        object_schemas.len()
    );
}

// AC2: the internally tagged `directional` light variant also denies unknown fields.
#[test]
fn directional_light_variant_denies_additional_properties() {
    let schema = shot_json_schema();
    let mut found = false;
    walk_schemas("#", &schema, &mut |_, sub| {
        let Some(map) = sub.as_object() else { return };
        let tag = map
            .get("properties")
            .and_then(|props| props.get("type"))
            .and_then(|tag| tag.get("const"));
        if tag == Some(&json!("directional")) {
            found = true;
            assert_eq!(
                map.get("additionalProperties"),
                Some(&Value::Bool(false)),
                "directional light variant: {sub}"
            );
        }
    });
    assert!(found, "no schema with `type: const \"directional\"` found");
}

// ---------------------------------------------------------------------------------------
// AC3: descriptions
// ---------------------------------------------------------------------------------------

// AC3: every property in the schema (at any depth, including the `type` tag of lights)
// has a non-empty `description` on the property schema itself.
#[test]
fn every_property_has_a_non_empty_description() {
    let schema = shot_json_schema();
    let properties = all_properties(&schema);
    let missing: Vec<String> = properties
        .iter()
        .filter(|(_, _, sub)| {
            sub.get("description")
                .and_then(Value::as_str)
                .is_none_or(|text| text.trim().is_empty())
        })
        .map(|(path, name, _)| format!("{path}/properties/{name}"))
        .collect();
    assert!(
        missing.is_empty(),
        "properties without a description: {missing:?}"
    );
    // Shot (10) + Output (2) + CameraSpec (8) + SetEntry (11) at least.
    assert!(
        properties.len() >= 31,
        "expected at least 31 properties, found {}",
        properties.len()
    );
}

/// Accepted unit words for a property name, by suffix (see the module doc).
fn unit_words(name: &str) -> Option<&'static [&'static str]> {
    // `_mm` must be tested before `_m`.
    if name.ends_with("_mm") {
        Some(&[
            "millimetre",
            "millimetres",
            "millimeter",
            "millimeters",
            "mm",
        ])
    } else if name.ends_with("_m") {
        Some(&["metre", "metres", "meter", "meters"])
    } else if name.ends_with("_s") {
        Some(&["second", "seconds"])
    } else if name.ends_with("_deg") {
        Some(&["degree", "degrees", "deg"])
    } else if name.ends_with("_px") {
        Some(&["pixel", "pixels", "px"])
    } else {
        None
    }
}

// AC3: descriptions of fields with a unit suffix mention the unit.
#[test]
fn unit_fields_mention_their_unit() {
    let schema = shot_json_schema();
    let mut checked = BTreeSet::new();
    let mut offenders = Vec::new();
    for (path, name, sub) in all_properties(&schema) {
        let Some(words) = unit_words(&name) else {
            continue;
        };
        checked.insert(name.clone());
        let description = sub
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_lowercase();
        let tokens: BTreeSet<&str> = description
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|token| !token.is_empty())
            .collect();
        if !words.iter().any(|word| tokens.contains(word)) {
            offenders.push(format!(
                "{path}/properties/{name}: {description:?} does not mention any of {words:?}"
            ));
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
    // The walk must have reached unit fields of every kind and depth.
    for name in [
        "duration_s",
        "width_px",
        "height_px",
        "position_m",
        "size_m",
        "yaw_deg",
        "rotation_deg",
        "offset_m",
        "width_m",
        "height_m",
        "sill_m",
        "focal_length_mm",
        "sensor_mm",
        "near_m",
        "far_m",
        "focus_distance_m",
    ] {
        assert!(
            checked.contains(name),
            "unit field `{name}` not found in the schema"
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC4: committed file is fresh
// ---------------------------------------------------------------------------------------

// AC4: `docs/schema/shot.schema.json` equals `shot_json_schema_string()`.
#[test]
fn committed_schema_file_is_up_to_date() {
    let path = workspace_root().join("docs/schema/shot.schema.json");
    let committed = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e}; run `{EXPORT_COMMAND}` to generate it",
            path.display()
        )
    });
    let generated = shot_json_schema_string();
    assert!(
        committed == generated,
        "{} is stale; run `{EXPORT_COMMAND}` and commit the result",
        path.display()
    );
}

// AC4: the string form is pretty-printed JSON of `shot_json_schema()` with exactly one
// trailing newline, and generation is deterministic.
#[test]
fn schema_string_is_pretty_json_with_trailing_newline() {
    let text = shot_json_schema_string();
    let expected = match serde_json::to_string_pretty(&shot_json_schema()) {
        Ok(pretty) => format!("{pretty}\n"),
        Err(e) => panic!("schema does not serialise: {e}"),
    };
    assert_eq!(text, expected);
    assert!(text.ends_with("}\n") && !text.ends_with("\n\n"));
    assert_eq!(
        shot_json_schema_string(),
        text,
        "generation must be deterministic"
    );
}

// Scope: the placeholder `docs/schema/.gitkeep` is removed once the schema is committed.
#[test]
fn schema_directory_placeholder_is_removed() {
    let placeholder = workspace_root().join("docs/schema/.gitkeep");
    let schema_file = workspace_root().join("docs/schema/shot.schema.json");
    assert!(
        schema_file.is_file(),
        "{} missing; run `{EXPORT_COMMAND}`",
        schema_file.display()
    );
    assert!(
        !placeholder.exists(),
        "remove the placeholder {}",
        placeholder.display()
    );
}

// ---------------------------------------------------------------------------------------
// AC5: valid fixture shots pass the minimal structural check
// ---------------------------------------------------------------------------------------

/// Valid fixture shots of issues #11-#13 written as JSON (checked as written).
const VALID_JSON_FIXTURES: [&str; 3] = ["minimal.json", "full.json", "camera_lighting.json"];
/// Valid fixture shots written as RON (parsed, then serialised to JSON with serde_json).
const VALID_RON_FIXTURES: [&str; 2] = ["full.ron", "camera_lighting.ron"];

// AC5: the JSON fixtures, exactly as written, are accepted.
#[test]
fn valid_json_fixtures_pass_the_structural_check() {
    for name in VALID_JSON_FIXTURES {
        let text = fixture(name);
        // Guard: the fixture really is a valid shot for the parser.
        if let Err(e) = parse_json(&text) {
            panic!("fixture {name} no longer parses: {e}");
        }
        let document: Value = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("fixture {name} is not JSON: {e}"));
        let errors = structural_errors(&document);
        assert!(
            errors.is_empty(),
            "{name} rejected by the schema: {errors:#?}"
        );
    }
}

// AC5: the RON fixtures, parsed and serialised to JSON (with explicit `null`s for
// omitted options and all defaults filled in), are accepted.
#[test]
fn valid_ron_fixtures_pass_the_structural_check() {
    for name in VALID_RON_FIXTURES {
        let shot = parse_ron(&fixture(name))
            .unwrap_or_else(|e| panic!("fixture {name} no longer parses: {e}"));
        let document = serde_json::to_value(&shot)
            .unwrap_or_else(|e| panic!("fixture {name} does not serialise to JSON: {e}"));
        let errors = structural_errors(&document);
        assert!(
            errors.is_empty(),
            "{name} rejected by the schema: {errors:#?}"
        );
    }
}

// AC5 (checker sanity): the check is not vacuous — a missing required field, an unknown
// top-level field, a misspelled nested field and an unknown light field are rejected.
#[test]
fn structural_check_rejects_invalid_shots() {
    let minimal: Value = match serde_json::from_str(&fixture("minimal.json")) {
        Ok(value) => value,
        Err(e) => panic!("minimal.json is not JSON: {e}"),
    };

    let mut missing_camera = minimal.clone();
    if let Some(object) = missing_camera.as_object_mut() {
        object.remove("camera");
    }
    assert!(
        !structural_errors(&missing_camera).is_empty(),
        "a shot without `camera` must be rejected"
    );

    let mut unknown_field = minimal.clone();
    unknown_field["speed"] = json!(2.0);
    assert!(
        !structural_errors(&unknown_field).is_empty(),
        "an unknown top-level field must be rejected"
    );

    let misspelled: Value = match serde_json::from_str(&fixture("misspelled_field.json")) {
        Ok(value) => value,
        Err(e) => panic!("misspelled_field.json is not JSON: {e}"),
    };
    assert!(
        !structural_errors(&misspelled).is_empty(),
        "`positon_m` in a set entry must be rejected"
    );

    let mut unknown_light_field = minimal;
    unknown_light_field["lighting"] = json!({
        "lights": [{ "type": "directional", "direction": [0.0, -1.0, 0.0], "intensity": 1.0, "radius_m": 2.0 }]
    });
    assert!(
        !structural_errors(&unknown_light_field).is_empty(),
        "an unknown field in a directional light must be rejected"
    );
}
