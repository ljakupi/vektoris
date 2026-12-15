//! Facade re-export of the shot JSON Schema (issue #35, AC6). Uses `vektoris::…` only.

use vektoris_testkit::paths::workspace_root;

// AC6: `vektoris::shot_json_schema_string()` equals the committed
// `docs/schema/shot.schema.json`, byte for byte.
#[test]
fn facade_schema_string_matches_committed_file() {
    let path = workspace_root().join("docs/schema/shot.schema.json");
    let committed =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert_eq!(vektoris::shot_json_schema_string(), committed);
}

// AC6: `vektoris::shot_json_schema()` is the parsed form of the same document.
#[test]
fn facade_schema_value_matches_string() {
    let value = vektoris::shot_json_schema();
    let path = workspace_root().join("docs/schema/shot.schema.json");
    let committed =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let parsed: serde_json::Value =
        serde_json::from_str(&committed).expect("committed schema is JSON");
    assert_eq!(value, parsed);
}
