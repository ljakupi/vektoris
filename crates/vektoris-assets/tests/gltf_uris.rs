//! Integration tests for issue #78: malformed and non-UTF-8 glTF URIs return
//! `ImportError::InvalidUri` instead of panicking; valid percent escapes still import.
//!
//! Every test writes a minimal `.gltf` (one triangle, positions in an external buffer)
//! into a temporary directory. Expected values are hand-computed from that triangle.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use tempfile::TempDir;
use vektoris_assets::gltf_import::{ImportError, ImportedModel, import_gltf};
use vektoris_core::glam::Vec3;

/// Triangle positions (0,0,0), (1,0,0), (0,1,0) as little-endian f32: 36 bytes.
const TRIANGLE: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

fn triangle_bytes() -> Vec<u8> {
    TRIANGLE
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// A minimal glTF document: one scene, one node, one mesh with a single triangle whose
/// positions live in the external buffer `buffer_uri`. `images_json` is inserted as the
/// top-level `images` array when given.
fn gltf_json(buffer_uri: &str, images_json: Option<&str>) -> String {
    let buffer_uri = serde_json::to_string(buffer_uri).expect("string serialises");
    let images = images_json
        .map(|i| format!(r#","images": {i}"#))
        .unwrap_or_default();
    format!(
        r#"{{
  "asset": {{ "version": "2.0" }},
  "scene": 0,
  "scenes": [{{ "nodes": [0] }}],
  "nodes": [{{ "mesh": 0 }}],
  "meshes": [{{ "primitives": [{{ "attributes": {{ "POSITION": 0 }} }}] }}],
  "accessors": [{{
    "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
    "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]
  }}],
  "bufferViews": [{{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }}],
  "buffers": [{{ "uri": {buffer_uri}, "byteLength": 36 }}]{images}
}}"#
    )
}

/// Writes `model.gltf` referencing `buffer_uri`, and (if given) the buffer file under
/// `bin_file_name`. Returns the temp dir (kept alive by the caller).
fn write_model(
    buffer_uri: &str,
    bin_file_name: Option<&str>,
    images_json: Option<&str>,
) -> TempDir {
    let dir = TempDir::new().expect("create temp dir");
    std::fs::write(
        dir.path().join("model.gltf"),
        gltf_json(buffer_uri, images_json),
    )
    .expect("write model.gltf");
    if let Some(name) = bin_file_name {
        std::fs::write(dir.path().join(name), triangle_bytes()).expect("write buffer file");
    }
    dir
}

/// Imports `dir/model.gltf`, turning a panic into a test failure with a clear message.
fn import_no_panic(dir: &Path) -> Result<ImportedModel, ImportError> {
    let path = dir.join("model.gltf");
    match catch_unwind(AssertUnwindSafe(|| import_gltf(&path))) {
        Ok(result) => result,
        Err(_) => panic!("import_gltf panicked on {}", path.display()),
    }
}

fn assert_invalid_uri(result: Result<ImportedModel, ImportError>, expected_uri: &str) {
    match result {
        Err(ImportError::InvalidUri { uri }) => assert_eq!(uri, expected_uri),
        Err(other) => panic!("expected InvalidUri {{ uri: {expected_uri:?} }}, got Err({other:?})"),
        Ok(_) => panic!("expected InvalidUri {{ uri: {expected_uri:?} }}, got Ok"),
    }
}

// AC1: buffer URI "%FF%FE.bin" percent-decodes to non-UTF-8 bytes; the importer returns
// InvalidUri with the raw URI and does not panic.
#[test]
fn non_utf8_buffer_uri_is_invalid_uri() {
    let dir = write_model("%FF%FE.bin", None, None);
    assert_invalid_uri(import_no_panic(dir.path()), "%FF%FE.bin");
}

// AC2: a malformed escape ("%G1" is not hex). The file exists under the literal name, so
// only URI validation (not a missing file) can reject it.
#[test]
fn non_hex_escape_buffer_uri_is_invalid_uri() {
    let dir = write_model("bad%G1.bin", Some("bad%G1.bin"), None);
    assert_invalid_uri(import_no_panic(dir.path()), "bad%G1.bin");
}

// AC2: a truncated trailing escape "%2".
#[test]
fn truncated_escape_buffer_uri_is_invalid_uri() {
    let dir = write_model("bad%2", Some("bad%2"), None);
    assert_invalid_uri(import_no_panic(dir.path()), "bad%2");
}

// AC3: an image URI "%C3%28.png" (0xC3 0x28 is not valid UTF-8) is rejected even though
// images are not decoded; the buffer itself is valid and present.
#[test]
fn non_utf8_image_uri_is_invalid_uri() {
    let dir = write_model(
        "plain.bin",
        Some("plain.bin"),
        Some(r#"[{ "uri": "%C3%28.png" }]"#),
    );
    assert_invalid_uri(import_no_panic(dir.path()), "%C3%28.png");
}

fn import_ok(dir: &Path, what: &str) -> ImportedModel {
    match import_no_panic(dir) {
        Ok(model) => model,
        Err(e) => panic!("{what}: import failed: {e:?}"),
    }
}

/// The plain-name reference model, checked against the hand-written triangle.
fn plain_reference() -> ImportedModel {
    let dir = write_model("plain.bin", Some("plain.bin"), None);
    let model = import_ok(dir.path(), "plain.bin");
    assert_eq!(model.meshes.len(), 1, "plain model has one mesh");
    let expected: Vec<Vec3> = TRIANGLE.iter().map(|&p| Vec3::from(p)).collect();
    assert_eq!(model.meshes[0].positions(), expected.as_slice());
    model
}

// AC4: "my%20model.bin" decodes to the file "my model.bin" and imports the same meshes
// as the plain-name file.
#[test]
fn space_escape_buffer_uri_imports() {
    let reference = plain_reference();
    let dir = write_model("my%20model.bin", Some("my model.bin"), None);
    let model = import_ok(dir.path(), "my%20model.bin");
    assert_eq!(model.meshes, reference.meshes);
}

// AC4: "mod%C3%A8le.bin" decodes to the file "modèle.bin" (U+00E8 = C3 A8 in UTF-8).
#[test]
fn non_ascii_escape_buffer_uri_imports() {
    let reference = plain_reference();
    let dir = write_model("mod%C3%A8le.bin", Some("modèle.bin"), None);
    let model = import_ok(dir.path(), "mod%C3%A8le.bin");
    assert_eq!(model.meshes, reference.meshes);
}
