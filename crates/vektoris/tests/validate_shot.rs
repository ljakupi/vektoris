//! `vektoris::validate_shot` and `vektoris::validation_input` (issue #98, AC2, AC3, AC7).
//!
//! Fixture catalog: built in a temp dir with `ingest_pack` (scale 1, up `+y`, forward
//! `+z`) from the CC0-1.0 conformance model `Box/Box.glb` (see
//! `tests/conformance/LICENSES.md`), as `furniture/crate_cube` with tags `crate`, `box`.
//! The helper is copied from `crates/vektoris-scene/tests/build_scene.rs`.
//! No GPU needed.

use std::path::PathBuf;

use serde_json::json;
use tempfile::TempDir;
use vektoris::{Error, ValidateError, ValidateOptions, validate_shot, validation_input};
use vektoris_assets::catalog::Catalog;
use vektoris_assets::ingest::ingest_pack;
use vektoris_scene::build_scene;
use vektoris_schema::load_json;
use vektoris_validate::{CatalogInfo, ObjectKind, SceneObject, TimeRange};

// ---------------------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------------------

fn conformance(relative: &str) -> PathBuf {
    vektoris_testkit::paths::fixture(format!("conformance/{relative}"))
}

/// A fixture catalog in a temp dir with one entry, `furniture/crate_cube` (Box.glb).
struct FixtureCatalog {
    _staging: TempDir,
    _manifests: TempDir,
    root: TempDir,
    catalog: Catalog,
}

fn fixture_catalog() -> FixtureCatalog {
    let staging = tempfile::tempdir().expect("staging dir");
    let manifests = tempfile::tempdir().expect("manifest dir");
    let root = tempfile::tempdir().expect("catalog dir");
    std::fs::create_dir_all(root.path().join("core")).expect("create core");
    std::fs::write(
        root.path().join("index.json"),
        "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
    )
    .expect("write index");
    std::fs::copy(conformance("Box/Box.glb"), staging.path().join("crate.glb")).expect("stage box");
    let manifest = manifests.path().join("fixture_pack.json");
    std::fs::write(
        &manifest,
        r##"{
  "pack": "fixture_pack",
  "source": "khronos",
  "license": {
    "spdx": "CC0-1.0",
    "author": "Cesium",
    "source_name": "Khronos glTF-Sample-Assets",
    "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
  },
  "normalize": { "scale": 1.0, "up": "+y", "forward": "+z" },
  "files": [
    { "path": "crate.glb", "id": "furniture/crate_cube", "tags": ["crate", "box"], "description": "Unit crate cube" }
  ]
}
"##,
    )
    .expect("write manifest");
    if let Err(e) = ingest_pack(&manifest, staging.path(), root.path()) {
        panic!("ingesting the fixture pack failed: {e}");
    }
    let catalog = match Catalog::load(root.path()) {
        Ok(c) => c,
        Err(e) => panic!("loading the fixture catalog failed: {e}"),
    };
    FixtureCatalog {
        _staging: staging,
        _manifests: manifests,
        root,
        catalog,
    }
}

/// Writes `text` as `shot.json` into a fresh temp dir and returns both.
fn shot_in_tempdir(text: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("shot dir");
    let path = dir.path().join("shot.json");
    std::fs::write(&path, text).expect("write shot");
    (dir, path)
}

/// The AC3 shot: a room, a ground, a primitive, a catalog prop (set, in this order) and
/// a `file:` cast entry; IDs chosen so that shot order differs from ID order.
fn mapping_shot() -> String {
    json!({
        "shot": "mapping",
        "duration_s": 2.5,
        "fps": 24,
        "output": { "width_px": 320, "height_px": 240 },
        "set": [
            { "id": "room", "generator": "room", "size_m": [5.0, 2.7, 4.0] },
            { "id": "ground", "generator": "ground", "size_m": [20.0, 0.0, 20.0] },
            {
                "id": "pillar", "primitive": "cylinder", "size_m": [0.5, 1.2, 0.5],
                "position_m": [1.0, 0.0, -1.0], "scale": 2.0
            },
            {
                "id": "crate", "asset": "catalog:furniture/crate_cube",
                "position_m": [-1.0, 0.0, 0.0], "scale": 1.5
            }
        ],
        "cast": [
            { "id": "actor", "asset": "file:actor.glb", "position_m": [0.0, 0.0, 1.0], "scale": 0.9 }
        ],
        "camera": { "position_m": [0.0, 1.6, 1.8], "look_at": [0.0, 0.5, 0.0] },
        "require_in_frame": ["pillar", "actor"]
    })
    .to_string()
}

fn simple_shot(set: serde_json::Value, fps: u32) -> String {
    json!({
        "shot": "simple",
        "duration_s": 2.0,
        "fps": fps,
        "output": { "width_px": 160, "height_px": 120 },
        "set": set,
        "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 0.5, 0.0] }
    })
    .to_string()
}

// ---------------------------------------------------------------------------------------
// AC2: schema and asset errors are errors, not diagnostics
// ---------------------------------------------------------------------------------------

// AC2: a shot with a schema problem (fps 23) returns `Err(Error::Invalid(issues))`.
#[test]
fn schema_problem_returns_invalid() {
    let text = simple_shot(
        json!([{ "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] }]),
        23,
    );
    let (_dir, path) = shot_in_tempdir(&text);
    match validate_shot(&path, &ValidateOptions::default()) {
        Err(Error::Invalid(issues)) => assert!(
            issues.iter().any(|i| i.code == "UNSUPPORTED_FPS"),
            "expected an UNSUPPORTED_FPS issue, got {issues:?}"
        ),
        other => panic!("expected Err(Error::Invalid(_)), got {other:?}"),
    }
}

// AC2: an unknown `catalog:` ID returns `Err(Error::AssetsMissing(_))` (bundled catalog).
#[test]
fn unknown_catalog_id_returns_assets_missing() {
    let text = simple_shot(
        json!([
            { "id": "ground", "generator": "ground", "size_m": [10.0, 0.0, 10.0] },
            { "id": "mystery_prop", "asset": "catalog:furniture/does_not_exist_x" }
        ]),
        24,
    );
    let (_dir, path) = shot_in_tempdir(&text);
    match validate_shot(&path, &ValidateOptions::default()) {
        Err(Error::AssetsMissing(missing)) => {
            assert_eq!(missing.len(), 1, "{missing:?}");
            assert_eq!(missing[0].object_id, "mystery_prop");
            assert_eq!(missing[0].reference, "catalog:furniture/does_not_exist_x");
        }
        other => panic!("expected Err(Error::AssetsMissing(_)), got {other:?}"),
    }
}

// Scope: `ValidateOptions::catalog` selects the catalog directory. A shot using the
// fixture catalog's prop validates with that catalog and is missing an asset without it.
#[test]
fn catalog_option_selects_the_catalog() {
    let fixture = fixture_catalog();
    let text = simple_shot(
        json!([
            { "id": "ground", "generator": "ground", "size_m": [10.0, 0.0, 10.0] },
            { "id": "crate", "asset": "catalog:furniture/crate_cube" }
        ]),
        24,
    );
    let (_dir, path) = shot_in_tempdir(&text);
    let with_catalog = ValidateOptions {
        catalog: Some(fixture.root.path().to_path_buf()),
    };
    if let Err(e) = validate_shot(&path, &with_catalog) {
        panic!("expected Ok with the fixture catalog, got {e:?}");
    }
    match validate_shot(&path, &ValidateOptions::default()) {
        Err(Error::AssetsMissing(missing)) => assert_eq!(missing[0].object_id, "crate"),
        other => panic!("expected Err(Error::AssetsMissing(_)) without it, got {other:?}"),
    }
}

// Scope: a catalog directory without `index.json` is a catalog error.
#[test]
fn unreadable_catalog_returns_catalog_error() {
    let empty = tempfile::tempdir().expect("empty dir");
    let text = simple_shot(
        json!([{ "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] }]),
        24,
    );
    let (_dir, path) = shot_in_tempdir(&text);
    let options = ValidateOptions {
        catalog: Some(empty.path().join("no_catalog_here")),
    };
    match validate_shot(&path, &options) {
        Err(Error::Catalog(_)) => {}
        other => panic!("expected Err(Error::Catalog(_)), got {other:?}"),
    }
}

// Scope (error mapping): `Error::Validate` converts from `ValidateError` and reports
// `VALIDATION_INPUT_INVALID` with the error's Display text and empty details.
#[test]
fn validate_error_reports_validation_input_invalid() {
    let error = Error::from(ValidateError::UnknownSubject {
        id: "ghost".to_owned(),
    });
    assert!(
        matches!(&error, Error::Validate(ValidateError::UnknownSubject { id }) if id == "ghost"),
        "got {error:?}"
    );
    let reports = error.report();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports[0].code, "VALIDATION_INPUT_INVALID");
    assert!(!reports[0].message.is_empty());
    assert_eq!(
        reports[0].message,
        "required subject `ghost` is not an object"
    );
    assert_eq!(reports[0].details, json!({}));
}

// ---------------------------------------------------------------------------------------
// AC3: validation_input mapping
// ---------------------------------------------------------------------------------------

// AC3: objects sorted by ID with kinds Room, Ground, Primitive, Prop, Character, the
// right nodes and scales, catalog info only for the catalog prop; required_in_frame in
// shot order; output_px from the shot; time_range [0, duration_s).
#[test]
fn validation_input_maps_shot_and_scene() {
    let fixture = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    std::fs::copy(conformance("Box/Box.glb"), dir.path().join("actor.glb")).expect("copy");
    let shot = match load_json(&mapping_shot()) {
        Ok(s) => s,
        Err(e) => panic!("mapping shot must be valid: {e:?}"),
    };
    let built = match build_scene(&shot, &fixture.catalog, dir.path()) {
        Ok(b) => b,
        Err(e) => panic!("mapping shot must build: {e}"),
    };
    let entry = fixture
        .catalog
        .get("furniture/crate_cube")
        .expect("fixture entry");
    assert_eq!(entry.tags, ["crate", "box"], "manifest tags");

    let input = validation_input(&shot, &built, &fixture.catalog);

    let node = |id: &str| *built.objects.get(id).expect("object node");
    let expected = vec![
        SceneObject {
            id: "actor".to_owned(),
            node: node("actor"),
            kind: ObjectKind::Character,
            scale: 0.9,
            catalog: None,
        },
        SceneObject {
            id: "crate".to_owned(),
            node: node("crate"),
            kind: ObjectKind::Prop,
            scale: 1.5,
            catalog: Some(CatalogInfo {
                id: "furniture/crate_cube".to_owned(),
                tags: entry.tags.clone(),
                dimensions_m: entry.dimensions_m,
            }),
        },
        SceneObject {
            id: "ground".to_owned(),
            node: node("ground"),
            kind: ObjectKind::Ground,
            scale: 1.0,
            catalog: None,
        },
        SceneObject {
            id: "pillar".to_owned(),
            node: node("pillar"),
            kind: ObjectKind::Primitive,
            scale: 2.0,
            catalog: None,
        },
        SceneObject {
            id: "room".to_owned(),
            node: node("room"),
            kind: ObjectKind::Room,
            scale: 1.0,
            catalog: None,
        },
    ];
    assert_eq!(input.objects, expected);
    assert_eq!(input.required_in_frame, ["pillar", "actor"]);
    assert_eq!(input.output_px, [320, 240]);
    assert_eq!(
        input.time_range,
        TimeRange {
            from_s: 0.0,
            to_s: 2.5
        }
    );
    assert!(
        std::ptr::eq(input.scene, &built.scene),
        "the input must borrow the built scene"
    );
}

// AC3: the node of every object is its group node in the built scene (named by its ID).
#[test]
fn validation_input_nodes_are_group_nodes() {
    let fixture = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    std::fs::copy(conformance("Box/Box.glb"), dir.path().join("actor.glb")).expect("copy");
    let shot = load_json(&mapping_shot()).unwrap_or_else(|e| panic!("valid: {e:?}"));
    let built =
        build_scene(&shot, &fixture.catalog, dir.path()).unwrap_or_else(|e| panic!("builds: {e}"));
    let input = validation_input(&shot, &built, &fixture.catalog);
    assert_eq!(input.objects.len(), 5);
    for object in &input.objects {
        assert_eq!(
            built.scene.node(object.node).name,
            object.id,
            "node of {}",
            object.id
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC7: facade-only use
// ---------------------------------------------------------------------------------------

/// AC7: the `use` lines of this module name only the `vektoris` crate.
mod facade_only {
    use vektoris::{
        Diagnostic, Error, ObjectKind, Report, Severity, TimeRange, ValidateError, ValidateOptions,
        validate_shot, validation_input,
    };

    // AC7: `vektoris::validate_shot(...)` and the diagnostic types, all through the facade.
    #[test]
    fn validate_through_the_facade_only() {
        let path = vektoris_testkit::paths::fixture("validators/cases/clean_ground/shot.json");
        let report: Report = match validate_shot(&path, &ValidateOptions::default()) {
            Ok(report) => report,
            Err(e) => panic!("clean_ground must validate: {e}"),
        };
        let mut errors = 0;
        for diagnostic in report.diagnostics() {
            let diagnostic: &Diagnostic = diagnostic;
            match diagnostic.severity {
                Severity::Error => errors += 1,
                Severity::Warning | Severity::Info => {}
            }
        }
        assert_eq!(errors, report.counts().errors);

        let made = Diagnostic::new(
            "EXAMPLE_CODE",
            Severity::Error,
            vec!["box".to_owned()],
            TimeRange {
                from_s: 0.0,
                to_s: 2.0,
            },
            "message",
            "fix",
        );
        assert!(matches!(made.severity, Severity::Error));
        assert!(Report::new(vec![made]).has_errors());

        let kind = ObjectKind::Prop;
        assert_ne!(kind, ObjectKind::Character);
        let error = Error::from(ValidateError::DuplicateObject {
            id: "box".to_owned(),
        });
        assert!(matches!(error, Error::Validate(_)));
        let _mapping = validation_input;
    }
}
