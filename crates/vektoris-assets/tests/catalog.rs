//! Integration tests for issue #15: catalog index format, loading and integrity checks.
//!
//! Fixture catalogs are written by hand into temp dirs (the on-disk JSON format is part of
//! the spec, so it is not produced by the code under test). The model is the conformance
//! `BoxVertexColors.glb` (CC0-1.0, see `tests/conformance/LICENSES.md`): one root node
//! (scene nodes `[0]`), a unit cube spanning [0, 1]³ (accessor min/max in the glTF JSON).
//! Its SHA-256 is pinned in `tests/conformance/samples.json`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vektoris_assets::catalog::{
    Catalog, CatalogEntry, CatalogError, EntryKind, License, Location, bundled_dir,
};
use vektoris_assets::gltf_import::{ColorEncoding, import_gltf};
use vektoris_assets::normalize::{Axis, Normalization};
use vektoris_core::glam::Vec3;

/// SHA-256 of `tests/conformance/BoxVertexColors/BoxVertexColors.glb` (samples.json).
const BOX_SHA256: &str = "9c48227f33b0ba2fbcf23b98ebf60d1c8ae0c6e6c5281e0aa3cc58affee10382";
/// Bytes of the unimportable fixture file and their SHA-256 (FIPS 180-2 test vector "abc").
const BROKEN_BYTES: &[u8] = b"abc";
const BROKEN_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

const BOX_FILE: &str = "core/test/box.glb";
const BROKEN_FILE: &str = "core/test/broken.glb";

/// One fixture entry; `json()` writes it in the documented `index.json` format.
#[derive(Clone)]
struct Fx {
    id: String,
    file: String,
    sha256: String,
    spdx: String,
    scale: f32,
    up: &'static str,
    forward: &'static str,
    offset_m: [f32; 3],
    dimensions_m: [f32; 3],
}

impl Fx {
    /// A clean entry for the box: ground point moved to the origin, dimensions 1 m.
    fn good(id: &str) -> Self {
        Self {
            id: id.into(),
            file: BOX_FILE.into(),
            sha256: BOX_SHA256.into(),
            spdx: "CC0-1.0".into(),
            scale: 1.0,
            up: "+y",
            forward: "+z",
            offset_m: [-0.5, 0.0, -0.5],
            dimensions_m: [1.0, 1.0, 1.0],
        }
    }

    fn json(&self) -> String {
        let [ox, oy, oz] = self.offset_m;
        let [dx, dy, dz] = self.dimensions_m;
        format!(
            r#"{{
      "id": "{id}",
      "kind": "prop",
      "tags": ["test", "box"],
      "description": "Unit cube",
      "file": "{file}",
      "location": "core",
      "normalize": {{ "scale": {scale:?}, "up": "{up}", "forward": "{forward}", "offset_m": [{ox:?}, {oy:?}, {oz:?}] }},
      "dimensions_m": [{dx:?}, {dy:?}, {dz:?}],
      "sha256": "{sha}",
      "license": {{
        "spdx": "{spdx}",
        "author": "Marco Hutter",
        "source_name": "Khronos glTF-Sample-Assets",
        "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
      }}
    }}"#,
            id = self.id,
            file = self.file,
            scale = self.scale,
            up = self.up,
            forward = self.forward,
            sha = self.sha256,
            spdx = self.spdx,
        )
    }
}

fn index_json(entries: &[Fx]) -> String {
    let body: Vec<String> = entries.iter().map(Fx::json).collect();
    format!(
        "{{\n  \"format_version\": 1,\n  \"entries\": [\n    {}\n  ]\n}}\n",
        body.join(",\n    ")
    )
}

/// A temp catalog with the box at `BOX_FILE`, the broken file at `BROKEN_FILE` and the
/// given raw `index.json` text.
fn catalog_dir_with_index(index: &str) -> TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    let core = dir.path().join("core/test");
    std::fs::create_dir_all(&core).expect("create core/test");
    std::fs::copy(
        vektoris_testkit::paths::fixture("conformance/BoxVertexColors/BoxVertexColors.glb"),
        dir.path().join(BOX_FILE),
    )
    .expect("copy BoxVertexColors.glb");
    std::fs::write(dir.path().join(BROKEN_FILE), BROKEN_BYTES).expect("write broken file");
    std::fs::write(dir.path().join("index.json"), index).expect("write index.json");
    dir
}

fn catalog_dir(entries: &[Fx]) -> TempDir {
    catalog_dir_with_index(&index_json(entries))
}

fn load(dir: &TempDir) -> Catalog {
    match Catalog::load(dir.path()) {
        Ok(c) => c,
        Err(e) => panic!("loading fixture catalog failed: {e}"),
    }
}

fn codes(catalog: &Catalog) -> Vec<(String, &'static str)> {
    catalog
        .verify()
        .into_iter()
        .map(|i| (i.entry_id, i.code))
        .collect()
}

fn assert_vec3_near(actual: Vec3, expected: Vec3, eps: f32, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "{what}: expected {expected:?}, got {actual:?}"
    );
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|e| panic!("canonicalize {}: {e}", path.display()))
}

// ---------------------------------------------------------------------------------------
// AC2: a clean fixture catalog
// ---------------------------------------------------------------------------------------

// AC2: the entry parses into the documented types (axes "+y"/"+z", kind, location,
// license) and the clean box entry verifies clean.
#[test]
fn box_entry_parses_and_verifies_clean() {
    let dir = catalog_dir(&[Fx::good("test/unit_box")]);
    let catalog = load(&dir);
    let expected = CatalogEntry {
        id: "test/unit_box".into(),
        kind: EntryKind::Prop,
        tags: vec!["test".into(), "box".into()],
        description: "Unit cube".into(),
        file: BOX_FILE.into(),
        location: Location::Core,
        normalize: Normalization {
            scale: 1.0,
            up: Axis::PosY,
            forward: Axis::PosZ,
            offset_m: [-0.5, 0.0, -0.5],
        },
        dimensions_m: [1.0, 1.0, 1.0],
        sha256: BOX_SHA256.into(),
        license: License {
            spdx: "CC0-1.0".into(),
            author: "Marco Hutter".into(),
            source_name: "Khronos glTF-Sample-Assets".into(),
            source_url: "https://github.com/KhronosGroup/glTF-Sample-Assets".into(),
        },
        dependencies: Vec::new(),
        base_color_encoding: ColorEncoding::Linear,
    };
    assert_eq!(catalog.index().format_version, 1);
    assert_eq!(catalog.entries(), std::slice::from_ref(&expected));
    assert_eq!(catalog.get("test/unit_box"), Some(&expected));
    assert_eq!(catalog.get("test/other"), None);
    assert_eq!(catalog.root(), dir.path());
    assert_eq!(
        catalog.entry_path(&expected),
        dir.path().join("core/test/box.glb")
    );
    assert_eq!(catalog.verify(), vec![], "clean entry has no issues");
}

// AC2: load_model returns the normalised model: ground point at the origin, size 1 m,
// single root "normalize" whose children are the file's original roots ([0]).
#[test]
fn load_model_returns_normalised_box() {
    let dir = catalog_dir(&[Fx::good("test/unit_box")]);
    let catalog = load(&dir);
    let model = match catalog.load_model("test/unit_box") {
        Ok(m) => m,
        Err(e) => panic!("load_model failed: {e}"),
    };
    let bounds = model.bounds().expect("box has a mesh");
    assert_vec3_near(bounds.ground_point(), Vec3::ZERO, 1e-5, "ground point");
    assert_vec3_near(bounds.size(), Vec3::ONE, 1e-5, "size");
    assert_vec3_near(bounds.min, Vec3::new(-0.5, 0.0, -0.5), 1e-5, "min");
    assert_vec3_near(bounds.max, Vec3::new(0.5, 1.0, 0.5), 1e-5, "max");

    assert_eq!(model.roots.len(), 1, "single root");
    let root = &model.nodes[model.roots[0]];
    assert_eq!(root.name.as_deref(), Some("normalize"), "root name");
    assert_eq!(root.parent, None, "root parent");
    assert_eq!(root.children, vec![0], "children are the file's roots");
    assert_eq!(model.nodes.len(), 2, "file node plus normalize node");
    assert_eq!(
        model.nodes[0].parent,
        Some(model.roots[0]),
        "old root parent"
    );
    assert_eq!(model.meshes.len(), 1, "mesh count");
}

// AC2 (1 mm tolerance): dimensions within 1 mm of the measured size verify clean.
#[test]
fn dimensions_within_one_millimetre_verify_clean() {
    let mut fx = Fx::good("test/unit_box");
    fx.dimensions_m = [1.0005, 0.9995, 1.0];
    let dir = catalog_dir(&[fx]);
    assert_eq!(load(&dir).verify(), vec![]);
}

// ---------------------------------------------------------------------------------------
// AC3: one fixture per integrity code
// ---------------------------------------------------------------------------------------

fn assert_only_code(fx: Fx, code: &'static str) {
    let id = fx.id.clone();
    let dir = catalog_dir(&[fx]);
    let catalog = load(&dir);
    let issues = catalog.verify();
    assert_eq!(
        issues
            .iter()
            .map(|i| (i.entry_id.as_str(), i.code))
            .collect::<Vec<_>>(),
        vec![(id.as_str(), code)],
        "issues: {issues:?}"
    );
    assert!(!issues[0].message.is_empty(), "message is empty");
}

// AC3: MISSING_FILE.
#[test]
fn missing_file_is_reported() {
    let mut fx = Fx::good("test/missing_box");
    fx.file = "core/test/does_not_exist.glb".into();
    assert_only_code(fx, "MISSING_FILE");
}

// AC3: HASH_MISMATCH.
#[test]
fn hash_mismatch_is_reported() {
    let mut fx = Fx::good("test/unit_box");
    fx.sha256 = "0".repeat(64);
    assert_only_code(fx, "HASH_MISMATCH");
}

// AC3: DISALLOWED_LICENSE (v1 allows only CC0-1.0).
#[test]
fn disallowed_license_is_reported() {
    let mut fx = Fx::good("test/unit_box");
    fx.spdx = "CC-BY-4.0".into();
    assert_only_code(fx, "DISALLOWED_LICENSE");
}

// AC3: DUPLICATE_ID; every issue names the duplicated ID, and `get` returns the first.
#[test]
fn duplicate_id_is_reported() {
    let first = Fx::good("test/unit_box");
    let mut second = Fx::good("test/unit_box");
    second.dimensions_m = [1.0005, 1.0, 1.0]; // still clean, but distinguishable
    let dir = catalog_dir(&[first, second]);
    let catalog = load(&dir);
    let issues = catalog.verify();
    assert!(!issues.is_empty(), "expected DUPLICATE_ID");
    for issue in &issues {
        assert_eq!(issue.entry_id, "test/unit_box", "{issue:?}");
        assert_eq!(issue.code, "DUPLICATE_ID", "{issue:?}");
    }
    assert_eq!(
        catalog.get("test/unit_box").map(|e| e.dimensions_m),
        Some([1.0, 1.0, 1.0]),
        "get returns the first entry with the ID"
    );
}

// AC3: INVALID_ID for IDs that are not `<category>/<name>` with both parts valid
// snake_case ObjectIds.
#[test]
fn malformed_ids_are_reported() {
    for id in [
        "unit_box",
        "test/Unit_Box",
        "Test/unit_box",
        "test/unit box",
        "test/unit_box/extra",
        "/unit_box",
        "test/",
        "test/unit__box",
        "",
    ] {
        assert_only_code(Fx::good(id), "INVALID_ID");
    }
}

// AC3: INVALID_NORMALIZATION for parallel axes (and for a scale that is not > 0).
#[test]
fn invalid_normalization_is_reported() {
    let mut parallel = Fx::good("test/unit_box");
    parallel.up = "+z";
    parallel.forward = "-z";
    assert_only_code(parallel, "INVALID_NORMALIZATION");

    let mut zero_scale = Fx::good("test/unit_box");
    zero_scale.scale = 0.0;
    assert_only_code(zero_scale, "INVALID_NORMALIZATION");
}

// AC3: IMPORT_FAILED for a file that exists and matches its hash but is not glTF; the
// message names entry ID, file and the importer's error.
#[test]
fn import_failure_is_reported() {
    let mut fx = Fx::good("test/broken_box");
    fx.file = BROKEN_FILE.into();
    fx.sha256 = BROKEN_SHA256.into();
    let dir = catalog_dir(std::slice::from_ref(&fx));
    let issues = load(&dir).verify();
    assert_eq!(issues.len(), 1, "issues: {issues:?}");
    assert_eq!(issues[0].code, "IMPORT_FAILED");
    assert_eq!(issues[0].entry_id, "test/broken_box");
    let message = &issues[0].message;
    assert!(message.contains("test/broken_box"), "message: {message}");
    assert!(message.contains("broken.glb"), "message: {message}");
    let import_error = import_gltf(&dir.path().join(BROKEN_FILE))
        .expect_err("broken file must not import")
        .to_string();
    assert!(
        message.contains(&import_error),
        "message {message:?} should contain the import error {import_error:?}"
    );
}

// AC3: DIMENSIONS_MISMATCH when a recorded dimension is off by more than 1 mm.
#[test]
fn dimensions_mismatch_is_reported() {
    let mut fx = Fx::good("test/unit_box");
    fx.dimensions_m = [1.0, 2.0, 1.0];
    assert_only_code(fx, "DIMENSIONS_MISMATCH");

    let mut slightly_off = Fx::good("test/unit_box");
    slightly_off.dimensions_m = [1.0, 1.0, 1.002];
    assert_only_code(slightly_off, "DIMENSIONS_MISMATCH");
}

// AC3: GROUND_POINT_OFFSET when the normalised ground point is not at the origin
// (offset [0, 0, 0] leaves it at (0.5, 0, 0.5)).
#[test]
fn ground_point_offset_is_reported() {
    let mut fx = Fx::good("test/unit_box");
    fx.offset_m = [0.0, 0.0, 0.0];
    assert_only_code(fx, "GROUND_POINT_OFFSET");

    let mut lifted = Fx::good("test/unit_box");
    lifted.offset_m = [-0.5, 0.01, -0.5];
    assert_only_code(lifted, "GROUND_POINT_OFFSET");
}

// AC3 / Scope: issues are sorted by entry ID, then code, regardless of index order.
#[test]
fn issues_are_sorted_by_entry_then_code() {
    let mut zeta = Fx::good("test/zeta");
    zeta.spdx = "CC-BY-4.0".into();
    let mut alpha = Fx::good("test/alpha");
    alpha.spdx = "CC-BY-4.0".into();
    alpha.dimensions_m = [2.0, 1.0, 1.0];
    let mut mid = Fx::good("test/mid");
    mid.file = "core/test/nope.glb".into();
    let dir = catalog_dir(&[zeta, alpha, mid]);
    assert_eq!(
        codes(&load(&dir)),
        vec![
            ("test/alpha".to_string(), "DIMENSIONS_MISMATCH"),
            ("test/alpha".to_string(), "DISALLOWED_LICENSE"),
            ("test/mid".to_string(), "MISSING_FILE"),
            ("test/zeta".to_string(), "DISALLOWED_LICENSE"),
        ]
    );
}

// Scope: load_model errors carry the entry context.
#[test]
fn load_model_errors() {
    let mut parallel = Fx::good("test/parallel");
    parallel.up = "+x";
    parallel.forward = "-x";
    let mut broken = Fx::good("test/broken");
    broken.file = BROKEN_FILE.into();
    broken.sha256 = BROKEN_SHA256.into();
    let dir = catalog_dir(&[parallel, broken]);
    let catalog = load(&dir);

    match catalog.load_model("test/nothing") {
        Err(CatalogError::UnknownId(id)) => assert_eq!(id, "test/nothing"),
        other => panic!("expected UnknownId, got {other:?}"),
    }
    match catalog.load_model("test/parallel") {
        Err(CatalogError::InvalidNormalization { id }) => assert_eq!(id, "test/parallel"),
        other => panic!("expected InvalidNormalization, got {other:?}"),
    }
    match catalog.load_model("test/broken") {
        Err(CatalogError::Import { id, path, .. }) => {
            assert_eq!(id, "test/broken");
            assert_eq!(path, dir.path().join(BROKEN_FILE));
        }
        other => panic!("expected Import, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC4: unknown fields are rejected with a Parse error naming the field
// ---------------------------------------------------------------------------------------

fn assert_parse_error_names(index: &str, field: &str) {
    let dir = catalog_dir_with_index(index);
    match Catalog::load(dir.path()) {
        Err(CatalogError::Parse { path, message }) => {
            assert_eq!(path, dir.path().join("index.json"), "path");
            assert!(
                message.contains(field),
                "message {message:?} should name {field:?}"
            );
        }
        other => panic!("expected CatalogError::Parse, got {other:?}"),
    }
}

// AC4: unknown top-level field.
#[test]
fn unknown_top_level_field_is_rejected() {
    assert_parse_error_names(
        r#"{ "format_version": 1, "entries": [], "colour_space": "srgb" }"#,
        "colour_space",
    );
}

// AC4: unknown entry, normalize and license fields.
#[test]
fn unknown_nested_fields_are_rejected() {
    let entry = Fx::good("test/unit_box").json();
    let with_entry_field = entry.replacen("\"kind\"", "\"weight_kg\": 3.0, \"kind\"", 1);
    let with_normalize_field = entry.replacen("\"scale\"", "\"rotation_deg\": 0, \"scale\"", 1);
    let with_license_field = entry.replacen("\"spdx\"", "\"year\": \"2023\", \"spdx\"", 1);
    for (body, field) in [
        (with_entry_field, "weight_kg"),
        (with_normalize_field, "rotation_deg"),
        (with_license_field, "year"),
    ] {
        assert_ne!(body, entry, "fixture edit for {field} applied");
        let index = format!("{{ \"format_version\": 1, \"entries\": [{body}] }}");
        assert_parse_error_names(&index, field);
    }
}

// Scope: format_version other than 1 is rejected; a missing index is an Io error.
#[test]
fn unsupported_format_version_and_missing_index() {
    let dir = catalog_dir_with_index(r#"{ "format_version": 2, "entries": [] }"#);
    match Catalog::load(dir.path()) {
        Err(CatalogError::UnsupportedFormatVersion { found }) => assert_eq!(found, 2),
        other => panic!("expected UnsupportedFormatVersion, got {other:?}"),
    }
    let empty = tempfile::tempdir().expect("temp dir");
    match Catalog::load(empty.path()) {
        Err(CatalogError::Io { path, .. }) => assert_eq!(path, empty.path().join("index.json")),
        other => panic!("expected Io, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC6: bundled_dir
// ---------------------------------------------------------------------------------------

// AC6: an override directory is returned unchanged.
#[test]
fn bundled_dir_returns_override() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert_eq!(bundled_dir(Some(dir.path().as_os_str())), dir.path());
    assert_eq!(
        bundled_dir(Some(OsStr::new("/some/where/catalog"))),
        PathBuf::from("/some/where/catalog")
    );
}

// AC6: without an override, the repository's `catalog/` directory.
#[test]
fn bundled_dir_defaults_to_repository_catalog() {
    let expected = vektoris_testkit::paths::workspace_root().join("catalog");
    assert_eq!(canonical(&bundled_dir(None)), canonical(&expected));
}

// AC6: `Catalog::bundled()` loads the directory `bundled_dir` resolves for the current
// environment (the test does not mutate the environment).
#[test]
fn bundled_catalog_loads_from_bundled_dir() {
    let dir = bundled_dir(std::env::var_os("VEKTORIS_CATALOG_DIR").as_deref());
    let catalog = match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("Catalog::bundled failed: {e}"),
    };
    assert_eq!(canonical(catalog.root()), canonical(&dir));
}
