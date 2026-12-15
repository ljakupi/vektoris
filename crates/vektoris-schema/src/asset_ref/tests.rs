//! Unit tests for `AssetRef` string parsing and serialisation (issue #11, AC5).
//! Field-path reporting for invalid references is tested in `tests/parse_shot.rs`.

use super::AssetRef;

fn parse(s: &str) -> Result<AssetRef, serde_json::Error> {
    serde_json::from_value(serde_json::Value::String(s.to_owned()))
}

// AC5: `catalog:<category>/<name>` parses into category and name.
#[test]
fn parses_catalog_reference() {
    let parsed = parse("catalog:furniture/chair_wood_01").expect("valid catalog reference");
    assert_eq!(
        parsed,
        AssetRef::Catalog {
            category: "furniture".to_owned(),
            name: "chair_wood_01".to_owned(),
        }
    );
}

// AC5: `file:<path>` parses into the relative path, kept verbatim.
#[test]
fn parses_file_reference() {
    let parsed = parse("file:props/lamp.glb").expect("valid file reference");
    assert_eq!(parsed, AssetRef::File("props/lamp.glb".to_owned()));
}

// AC5: both forms serialise back to the exact string they were written as.
#[test]
fn serialises_as_the_original_string() {
    let catalog = AssetRef::Catalog {
        category: "furniture".to_owned(),
        name: "chair_wood_01".to_owned(),
    };
    let file = AssetRef::File("props/lamp.glb".to_owned());
    assert_eq!(
        serde_json::to_value(&catalog).expect("serialise catalog"),
        serde_json::Value::String("catalog:furniture/chair_wood_01".to_owned())
    );
    assert_eq!(
        serde_json::to_value(&file).expect("serialise file"),
        serde_json::Value::String("file:props/lamp.glb".to_owned())
    );
}

// AC5: string -> AssetRef -> string -> AssetRef is lossless.
#[test]
fn round_trips_through_serialisation() {
    for text in ["catalog:furniture/chair_wood_01", "file:props/lamp.glb"] {
        let first = parse(text).expect("valid reference");
        let json = serde_json::to_string(&first).expect("serialise");
        assert_eq!(json, format!("\"{text}\""));
        let second: AssetRef = serde_json::from_str(&json).expect("parse again");
        assert_eq!(first, second);
    }
}

// AC5: references without a scheme, without a category, with a foreign scheme, or with
// an empty file path are rejected.
#[test]
fn rejects_invalid_references() {
    for text in [
        "chair",
        "catalog:chair",
        "http://example.com/chair.glb",
        "file:",
    ] {
        assert!(
            parse(text).is_err(),
            "`{text}` must be rejected as an asset reference"
        );
    }
}

// AC5: a non-string value is not an asset reference.
#[test]
fn rejects_non_string_values() {
    let result: Result<AssetRef, _> = serde_json::from_str("42");
    assert!(result.is_err());
}
