//! Integrity of the Khronos glTF conformance fixtures (issue #7, acceptance criterion 1).
//!
//! `tests/conformance/samples.json` must list exactly the five pinned models with their
//! files, source URLs at the pinned commit, SHA-256, license and attribution, and every
//! listed file must exist and match its hash.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

const COMMIT: &str = "6927e3f720516e33929f0361d564a2c075f4b3d2";

/// Files of one model as (local path under `tests/conformance/`, path under `Models/`
/// in the repository).
type Files = Vec<(&'static str, &'static str)>;

/// Model -> (license, files).
fn expected() -> BTreeMap<&'static str, (&'static str, Files)> {
    BTreeMap::from([
        (
            "Triangle",
            (
                "CC0-1.0",
                vec![
                    ("Triangle/Triangle.gltf", "Triangle/glTF/Triangle.gltf"),
                    ("Triangle/Triangle.bin", "Triangle/glTF/Triangle.bin"),
                ],
            ),
        ),
        (
            "SimpleMeshes",
            (
                "CC0-1.0",
                vec![
                    (
                        "SimpleMeshes/SimpleMeshes.gltf",
                        "SimpleMeshes/glTF/SimpleMeshes.gltf",
                    ),
                    (
                        "SimpleMeshes/SimpleMeshes.bin",
                        "SimpleMeshes/glTF/SimpleMeshes.bin",
                    ),
                ],
            ),
        ),
        (
            "BoxVertexColors",
            (
                "CC0-1.0",
                vec![(
                    "BoxVertexColors/BoxVertexColors.glb",
                    "BoxVertexColors/glTF-Binary/BoxVertexColors.glb",
                )],
            ),
        ),
        (
            "Box",
            (
                "CC-BY-4.0",
                vec![("Box/Box.glb", "Box/glTF-Binary/Box.glb")],
            ),
        ),
        (
            "OrientationTest",
            (
                "CC-BY-4.0",
                vec![(
                    "OrientationTest/OrientationTest.glb",
                    "OrientationTest/glTF-Binary/OrientationTest.glb",
                )],
            ),
        ),
    ])
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn samples() -> serde_json::Value {
    let path = vektoris_testkit::paths::fixture("conformance/samples.json");
    let text = std::fs::read_to_string(&path).expect("read tests/conformance/samples.json");
    serde_json::from_str(&text).expect("parse samples.json")
}

// AC1: samples.json lists exactly the five models with license, attribution and files.
#[test]
fn samples_json_lists_the_five_models() {
    let samples = samples();
    let models = samples["models"].as_array().expect("models array");
    let expected = expected();
    let mut seen = BTreeMap::new();
    for m in models {
        let name = m["model"].as_str().expect("model name");
        let (license, files) = expected
            .get(name)
            .unwrap_or_else(|| panic!("unexpected model {name} in samples.json"));
        assert_eq!(m["license"].as_str(), Some(*license), "{name}: license");
        let attribution = m["attribution"].as_str().unwrap_or_default();
        assert!(
            !attribution.trim().is_empty(),
            "{name}: attribution missing"
        );
        let listed: Vec<(String, String)> = m["files"]
            .as_array()
            .expect("files array")
            .iter()
            .map(|f| {
                (
                    f["path"].as_str().expect("file path").to_owned(),
                    f["url"].as_str().expect("file url").to_owned(),
                )
            })
            .collect();
        let wanted: Vec<(String, String)> = files
            .iter()
            .map(|(local, remote)| {
                (
                    (*local).to_owned(),
                    format!(
                        "https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/{COMMIT}/Models/{remote}"
                    ),
                )
            })
            .collect();
        assert_eq!(listed, wanted, "{name}: files and pinned URLs");
        assert!(
            seen.insert(name.to_owned(), ()).is_none(),
            "{name} listed twice"
        );
    }
    let names: Vec<&str> = seen.keys().map(String::as_str).collect();
    let wanted: Vec<&str> = expected.keys().copied().collect();
    assert_eq!(names, wanted, "models in samples.json");
}

// AC1: every listed file exists and matches its recorded SHA-256.
#[test]
fn conformance_files_match_their_hashes() {
    let samples = samples();
    let mut checked = 0;
    for m in samples["models"].as_array().expect("models array") {
        for f in m["files"].as_array().expect("files array") {
            let rel = f["path"].as_str().expect("file path");
            let recorded = f["sha256"].as_str().expect("sha256");
            assert_eq!(recorded.len(), 64, "{rel}: sha256 must be 64 hex digits");
            let path = vektoris_testkit::paths::fixture(format!("conformance/{rel}"));
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|e| panic!("{}: cannot read: {e}", path.display()));
            assert_eq!(sha256_hex(&bytes), recorded, "{rel}: SHA-256 mismatch");
            checked += 1;
        }
    }
    assert_eq!(checked, 7, "number of fixture files checked");
}

// AC1 (CC-BY-4.0 attribution): LICENSES.md names every CC-BY model.
#[test]
fn licenses_md_attributes_cc_by_models() {
    let path = vektoris_testkit::paths::fixture("conformance/LICENSES.md");
    let text = std::fs::read_to_string(&path).expect("read tests/conformance/LICENSES.md");
    for (model, artist) in [("Box", "Cesium"), ("OrientationTest", "Khronos")] {
        assert!(text.contains(model), "LICENSES.md does not mention {model}");
        assert!(
            text.contains(artist),
            "LICENSES.md does not credit {artist}"
        );
    }
    assert!(text.contains("CC-BY-4.0") || text.contains("CC BY 4.0"));
}
