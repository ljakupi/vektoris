//! `Error::report()`, the `From` conversions and the guide's error table (issue #23,
//! AC3–AC4).
//!
//! Every `Error` here is built by hand; the expected `code` and `details` are the table
//! "Error codes" of issue #23. No GPU needed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::json;
use vektoris::{
    BuildError, CameraError, CatalogError, Error, ErrorReport, ImportError, MissingAsset,
    RenderError, SceneError, SchemaError, SchemaIssue, SearchHit, ValidateError,
};
use vektoris_camera::{Camera, Lens};
use vektoris_core::Transform;
use vektoris_core::glam::Vec3;
use vektoris_scene::Scene;
use vektoris_scene::generators::GeneratorError;
use vektoris_scene::primitives::{Primitive, PrimitiveError};
use vektoris_schema::{Format, LoadError};

/// The 18 fixed `ErrorReport` codes of issue #23, plus `VALIDATION_INPUT_INVALID` (#98)
/// and `NO_FRAMES` (#100) (owner decision 2026-12-15: stable public
/// interface). `Error::Invalid` uses the schema codes of guide §8.1 instead. Issues that
/// add codes extend this list at their RED step.
const ALL_CODES: [&str; 20] = [
    "SHOT_UNREADABLE",
    "SHOT_PARSE_ERROR",
    "ASSET_MISSING",
    "CATALOG_UNAVAILABLE",
    "INVALID_NORMALIZATION",
    "IMPORT_FAILED",
    "FILE_ASSET_FAILED",
    "PRIMITIVE_FAILED",
    "GENERATOR_FAILED",
    "INVALID_LENS",
    "DEGENERATE_LOOK_AT",
    "INVALID_ASPECT",
    "SCENE_ERROR",
    "INVALID_OUTPUT_SIZE",
    "GPU_UNAVAILABLE",
    "GPU_ERROR",
    "IO_ERROR",
    "INVALID_TIME",
    "VALIDATION_INPUT_INVALID",
    "NO_FRAMES",
];

// ---------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------

/// A real `SceneError` (`SceneError` IDs cannot be built directly): a parent node from
/// another, larger scene.
fn scene_error() -> SceneError {
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Lens::default())
        .expect("valid look-at");
    let mut big = Scene::new(camera);
    big.add_node("a", None, Transform::IDENTITY, None)
        .expect("root node");
    let foreign = big
        .add_node("b", None, Transform::IDENTITY, None)
        .expect("second node");
    let mut empty = Scene::new(camera);
    empty
        .add_node("c", Some(foreign), Transform::IDENTITY, None)
        .expect_err("unknown parent")
}

fn issue(path: &str, code: &'static str, message: &str, fix: &str) -> SchemaIssue {
    SchemaIssue {
        path: path.to_owned(),
        code,
        message: message.to_owned(),
        fix: fix.to_owned(),
    }
}

fn two_issues() -> Vec<SchemaIssue> {
    vec![
        issue(
            "fps",
            "UNSUPPORTED_FPS",
            "23 fps is not supported",
            "use 24, 25, 30, 48, 50 or 60",
        ),
        issue(
            "set[0].id",
            "INVALID_ID",
            "invalid object id \"Bad-Id\"",
            "rename to snake_case",
        ),
    ]
}

fn hit() -> SearchHit {
    SearchHit {
        id: "furniture/crate_cube".to_owned(),
        score: 3,
        dimensions_m: [1.0, 1.0, 1.0],
        description: "Unit crate cube".to_owned(),
        tags: vec!["crate".to_owned(), "box".to_owned()],
        matched_tokens: vec!["crate".to_owned()],
    }
}

fn two_missing() -> Vec<MissingAsset> {
    vec![
        MissingAsset {
            object_id: "zebra_prop".to_owned(),
            reference: "catalog:furniture/crate_large".to_owned(),
            candidates: vec![hit()],
        },
        MissingAsset {
            object_id: "apple_prop".to_owned(),
            reference: "catalog:furniture/qqq_zzz".to_owned(),
            candidates: vec![],
        },
    ]
}

/// `(label, error, expected code, expected details)` for every single-report row of the
/// issue's table.
fn single_report_cases() -> Vec<(&'static str, Error, &'static str, serde_json::Value)> {
    vec![
        (
            "Schema(Io)",
            Error::Schema(SchemaError::Io {
                path: PathBuf::from("shots/a.json"),
                message: "not found".to_owned(),
            }),
            "SHOT_UNREADABLE",
            json!({}),
        ),
        (
            "Schema(Syntax)",
            Error::Schema(SchemaError::Syntax {
                format: Format::Json,
                line: 3,
                column: 7,
                message: "expected value".to_owned(),
            }),
            "SHOT_PARSE_ERROR",
            json!({}),
        ),
        (
            "Schema(Field)",
            Error::Schema(SchemaError::Field {
                path: "set[1]".to_owned(),
                message: "unknown field `colour`".to_owned(),
            }),
            "SHOT_PARSE_ERROR",
            json!({}),
        ),
        (
            "Schema(UnsupportedExtension)",
            Error::Schema(SchemaError::UnsupportedExtension {
                path: PathBuf::from("shots/a.yaml"),
            }),
            "SHOT_PARSE_ERROR",
            json!({}),
        ),
        (
            "Catalog(Io)",
            Error::Catalog(CatalogError::Io {
                path: PathBuf::from("catalog/index.json"),
                message: "not found".to_owned(),
            }),
            "CATALOG_UNAVAILABLE",
            json!({}),
        ),
        (
            "Catalog(Parse)",
            Error::Catalog(CatalogError::Parse {
                path: PathBuf::from("catalog/index.json"),
                message: "expected value".to_owned(),
            }),
            "CATALOG_UNAVAILABLE",
            json!({}),
        ),
        (
            "Catalog(UnsupportedFormatVersion)",
            Error::Catalog(CatalogError::UnsupportedFormatVersion { found: 2 }),
            "CATALOG_UNAVAILABLE",
            json!({}),
        ),
        (
            "Catalog(UnknownId)",
            Error::Catalog(CatalogError::UnknownId("furniture/sofa_x".to_owned())),
            "ASSET_MISSING",
            json!({ "reference": "catalog:furniture/sofa_x" }),
        ),
        (
            "Catalog(InvalidNormalization)",
            Error::Catalog(CatalogError::InvalidNormalization {
                id: "furniture/sofa_x".to_owned(),
            }),
            "INVALID_NORMALIZATION",
            json!({ "id": "furniture/sofa_x" }),
        ),
        (
            "Catalog(Import)",
            Error::Catalog(CatalogError::Import {
                id: "furniture/sofa_x".to_owned(),
                path: PathBuf::from("core/kenney/sofa_x.glb"),
                source: ImportError::NoScene,
            }),
            "IMPORT_FAILED",
            json!({ "id": "furniture/sofa_x", "path": "core/kenney/sofa_x.glb" }),
        ),
        (
            "Build(FileAsset)",
            Error::Build(BuildError::FileAsset {
                object_id: "file_box".to_owned(),
                path: PathBuf::from("shots/Box.glb"),
                source: ImportError::NoScene,
            }),
            "FILE_ASSET_FAILED",
            json!({ "object_id": "file_box", "path": "shots/Box.glb" }),
        ),
        (
            "Build(Primitive)",
            Error::Build(BuildError::Primitive {
                object_id: "pill".to_owned(),
                source: PrimitiveError::InvalidSize {
                    kind: Primitive::Capsule,
                    size_m: [1.0, 0.5, 1.0],
                    reason: "height below diameter",
                },
            }),
            "PRIMITIVE_FAILED",
            json!({ "object_id": "pill" }),
        ),
        (
            "Build(Generator)",
            Error::Build(BuildError::Generator {
                object_id: "room".to_owned(),
                source: GeneratorError::InvalidSize {
                    reason: "size must be positive",
                },
            }),
            "GENERATOR_FAILED",
            json!({ "object_id": "room" }),
        ),
        (
            "Build(Camera(InvalidLens))",
            Error::Build(BuildError::Camera(CameraError::InvalidLens {
                reason: "near_m must be below far_m",
            })),
            "INVALID_LENS",
            json!({ "reason": "near_m must be below far_m" }),
        ),
        (
            "Camera(InvalidLens)",
            Error::Camera(CameraError::InvalidLens {
                reason: "focal length must be positive",
            }),
            "INVALID_LENS",
            json!({ "reason": "focal length must be positive" }),
        ),
        (
            "Build(Camera(DegenerateLookAt))",
            Error::Build(BuildError::Camera(CameraError::DegenerateLookAt)),
            "DEGENERATE_LOOK_AT",
            json!({}),
        ),
        (
            "Camera(DegenerateLookAt)",
            Error::Camera(CameraError::DegenerateLookAt),
            "DEGENERATE_LOOK_AT",
            json!({}),
        ),
        (
            "Camera(InvalidAspect)",
            Error::Camera(CameraError::InvalidAspect { aspect: -1.5 }),
            "INVALID_ASPECT",
            json!({ "aspect": -1.5 }),
        ),
        (
            "Build(Scene)",
            Error::Build(BuildError::Scene(scene_error())),
            "SCENE_ERROR",
            json!({}),
        ),
        (
            "Scene",
            Error::Scene(scene_error()),
            "SCENE_ERROR",
            json!({}),
        ),
        (
            "Import(Io)",
            Error::Import(ImportError::Io {
                path: PathBuf::from("models/missing.glb"),
                message: "not found".to_owned(),
            }),
            "IMPORT_FAILED",
            json!({ "path": "models/missing.glb" }),
        ),
        (
            "Import(NoScene)",
            Error::Import(ImportError::NoScene),
            "IMPORT_FAILED",
            json!({}),
        ),
        (
            "Import(Gltf)",
            Error::Import(ImportError::Gltf("bad json".to_owned())),
            "IMPORT_FAILED",
            json!({}),
        ),
        (
            "Render(InvalidSize)",
            Error::Render(RenderError::InvalidSize {
                width_px: 0,
                height_px: 120,
                max_px: 8192,
            }),
            "INVALID_OUTPUT_SIZE",
            json!({ "width_px": 0, "height_px": 120, "max_px": 8192 }),
        ),
        (
            "Render(NoAdapter)",
            Error::Render(RenderError::NoAdapter("none".to_owned())),
            "GPU_UNAVAILABLE",
            json!({}),
        ),
        (
            "Render(DeviceRequest)",
            Error::Render(RenderError::DeviceRequest("refused".to_owned())),
            "GPU_UNAVAILABLE",
            json!({}),
        ),
        (
            "Render(Readback)",
            Error::Render(RenderError::Readback("map failed".to_owned())),
            "GPU_ERROR",
            json!({}),
        ),
        (
            "Render(Gpu)",
            Error::Render(RenderError::Gpu("validation".to_owned())),
            "GPU_ERROR",
            json!({}),
        ),
        (
            "Render(Io)",
            Error::Render(RenderError::Io("disk full".to_owned())),
            "IO_ERROR",
            json!({}),
        ),
        (
            "InvalidTime",
            Error::InvalidTime {
                time_s: 2.5,
                duration_s: 2.0,
            },
            "INVALID_TIME",
            json!({ "time_s": 2.5, "duration_s": 2.0 }),
        ),
        (
            "Validate",
            Error::Validate(ValidateError::DuplicateObject {
                id: "crate".to_owned(),
            }),
            "VALIDATION_INPUT_INVALID",
            json!({}),
        ),
        (
            "NoFrames",
            Error::Render(RenderError::NoFrames),
            "NO_FRAMES",
            json!({}),
        ),
    ]
}

/// AC4: exactly the keys `code`, `message`, `details`; `details` is an object.
fn assert_report_shape(label: &str, report: &ErrorReport) {
    let value = serde_json::to_value(report).expect("ErrorReport serialises");
    let object = value.as_object().expect("report is a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["code", "details", "message"],
        "{label}: keys of {value}"
    );
    assert!(
        object["details"].is_object(),
        "{label}: details must be an object (never null): {value}"
    );
}

// ---------------------------------------------------------------------------------------
// AC3: camera build errors map to stable codes
// ---------------------------------------------------------------------------------------

// AC3: `Error::from(BuildError::Camera(InvalidLens { reason: "x" }))` reports
// `INVALID_LENS` with `details.reason == "x"`.
#[test]
fn build_camera_invalid_lens_reports_invalid_lens_with_reason() {
    let error = Error::from(BuildError::Camera(CameraError::InvalidLens { reason: "x" }));
    assert!(
        matches!(
            &error,
            Error::Build(BuildError::Camera(CameraError::InvalidLens { reason: "x" }))
        ),
        "BuildError::Camera converts to Error::Build, got {error:?}"
    );
    let reports = error.report();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_report_shape("Build(Camera(InvalidLens))", &reports[0]);
    assert_eq!(reports[0].code, "INVALID_LENS");
    assert_eq!(reports[0].details, json!({ "reason": "x" }));
}

// ---------------------------------------------------------------------------------------
// AC3/AC4: every row of the issue's code table
// ---------------------------------------------------------------------------------------

// AC4: every single-report variant gives exactly one report with the table's code and
// details, `message` = the error's `Display` text, and the JSON shape of AC4.
#[test]
fn every_table_row_gives_its_code_and_details() {
    let mut failures = Vec::new();
    for (label, error, code, details) in single_report_cases() {
        let reports = error.report();
        if reports.len() != 1 {
            failures.push(format!("{label}: expected 1 report, got {reports:?}"));
            continue;
        }
        let report = &reports[0];
        assert_report_shape(label, report);
        if report.code != code {
            failures.push(format!("{label}: code {:?}, expected {code}", report.code));
        }
        if report.details != details {
            failures.push(format!(
                "{label}: details {}, expected {details}",
                report.details
            ));
        }
        if report.message != error.to_string() {
            failures.push(format!(
                "{label}: message {:?}, expected Display {:?}",
                report.message,
                error.to_string()
            ));
        }
    }
    assert!(failures.is_empty(), "\n  {}", failures.join("\n  "));
}

// AC4: `Invalid` gives one report per issue, in issue order, with the issue's own code
// and `details` `{path, fix}`; the message carries the issue's message.
#[test]
fn invalid_gives_one_report_per_issue_in_order() {
    let error = Error::Invalid(two_issues());
    let reports = error.report();
    assert_eq!(reports.len(), 2, "{reports:?}");
    let expected = [
        (
            "UNSUPPORTED_FPS",
            json!({ "path": "fps", "fix": "use 24, 25, 30, 48, 50 or 60" }),
            "23 fps is not supported",
        ),
        (
            "INVALID_ID",
            json!({ "path": "set[0].id", "fix": "rename to snake_case" }),
            "invalid object id \"Bad-Id\"",
        ),
    ];
    for (report, (code, details, message)) in reports.iter().zip(expected) {
        assert_report_shape(code, report);
        assert_eq!(report.code, code);
        assert_eq!(report.details, details, "{code}");
        assert!(
            report.message.contains(message),
            "{code}: message {:?} must contain the issue message {message:?}",
            report.message
        );
    }
}

// AC4: `AssetsMissing` gives one `ASSET_MISSING` per asset, in order, with the
// `MissingAsset` serialised as `details` (hand-written: `SearchHit` field names).
#[test]
fn assets_missing_gives_one_report_per_asset_with_serialised_details() {
    let error = Error::AssetsMissing(two_missing());
    let reports = error.report();
    assert_eq!(reports.len(), 2, "{reports:?}");
    let expected = [
        json!({
            "object_id": "zebra_prop",
            "reference": "catalog:furniture/crate_large",
            "candidates": [{
                "id": "furniture/crate_cube",
                "score": 3,
                "dimensions_m": [1.0, 1.0, 1.0],
                "description": "Unit crate cube",
                "tags": ["crate", "box"],
                "matched_tokens": ["crate"]
            }]
        }),
        json!({
            "object_id": "apple_prop",
            "reference": "catalog:furniture/qqq_zzz",
            "candidates": []
        }),
    ];
    for (report, details) in reports.iter().zip(expected) {
        assert_report_shape("AssetsMissing", report);
        assert_eq!(report.code, "ASSET_MISSING");
        let reference = details["reference"].as_str().expect("reference").to_owned();
        assert_eq!(report.details, details);
        assert!(
            report.message.contains(&reference),
            "message {:?} must name {reference}",
            report.message
        );
    }
}

// AC4: the hand-made errors cover exactly the 20 fixed codes (NO_FRAMES added by #100).
#[test]
fn table_cases_cover_exactly_the_fixed_codes() {
    let mut seen: BTreeSet<String> = single_report_cases()
        .into_iter()
        .flat_map(|(_, error, _, _)| error.report().into_iter().map(|r| r.code))
        .collect();
    seen.extend(
        Error::AssetsMissing(two_missing())
            .report()
            .into_iter()
            .map(|r| r.code),
    );
    let expected: BTreeSet<String> = ALL_CODES.iter().map(|c| (*c).to_owned()).collect();
    assert_eq!(seen, expected);
}

// ---------------------------------------------------------------------------------------
// Interface sketch: conversions and Display
// ---------------------------------------------------------------------------------------

// Interface sketch: `From<LoadError>`: Schema → Schema, Invalid → Invalid.
#[test]
fn from_load_error_maps_schema_and_invalid() {
    let error = Error::from(LoadError::Schema(SchemaError::Io {
        path: PathBuf::from("a.json"),
        message: "not found".to_owned(),
    }));
    assert!(
        matches!(&error, Error::Schema(SchemaError::Io { .. })),
        "got {error:?}"
    );
    let error = Error::from(LoadError::Invalid(two_issues()));
    assert!(
        matches!(&error, Error::Invalid(issues) if issues.len() == 2
            && issues[0].code == "UNSUPPORTED_FPS" && issues[1].code == "INVALID_ID"),
        "got {error:?}"
    );
}

// Interface sketch: `From<BuildError>`: AssetsMissing → AssetsMissing, Catalog → Catalog,
// every other variant → Build.
#[test]
fn from_build_error_maps_missing_catalog_and_others() {
    let error = Error::from(BuildError::AssetsMissing(two_missing()));
    assert!(
        matches!(&error, Error::AssetsMissing(v) if v.len() == 2
            && v[0].object_id == "zebra_prop" && v[1].object_id == "apple_prop"),
        "got {error:?}"
    );
    let error = Error::from(BuildError::Catalog(CatalogError::UnknownId(
        "furniture/x".to_owned(),
    )));
    assert!(
        matches!(&error, Error::Catalog(CatalogError::UnknownId(id)) if id == "furniture/x"),
        "got {error:?}"
    );
    let error = Error::from(BuildError::Camera(CameraError::DegenerateLookAt));
    assert!(
        matches!(
            &error,
            Error::Build(BuildError::Camera(CameraError::DegenerateLookAt))
        ),
        "got {error:?}"
    );
    let error = Error::from(BuildError::Scene(scene_error()));
    assert!(
        matches!(&error, Error::Build(BuildError::Scene(_))),
        "got {error:?}"
    );
    let error = Error::from(BuildError::Generator {
        object_id: "room".to_owned(),
        source: GeneratorError::InvalidSize { reason: "bad" },
    });
    assert!(
        matches!(&error, Error::Build(BuildError::Generator { object_id, .. }) if object_id == "room"),
        "got {error:?}"
    );
}

// Interface sketch: `Invalid` displays the issue count and the first issue;
// `AssetsMissing` displays as `BuildError::AssetsMissing`.
#[test]
fn display_of_invalid_and_assets_missing() {
    let text = Error::Invalid(two_issues()).to_string();
    assert!(
        text.contains('2') && text.contains("23 fps is not supported"),
        "Invalid Display must give the count and the first issue: {text:?}"
    );
    let text = Error::AssetsMissing(two_missing()).to_string();
    assert_eq!(text, BuildError::AssetsMissing(two_missing()).to_string());
}

// ---------------------------------------------------------------------------------------
// AC4: guide §8.3 lists every code
// ---------------------------------------------------------------------------------------

// AC4: every fixed code appears in backticks in a table row of the new §8.3
// "Error reports" of `docs/agent-guide.md`, which follows §8.2.
#[test]
fn guide_section_8_3_lists_every_code() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent-guide.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("### 8.3") && l.contains("Error reports"))
        .expect("docs/agent-guide.md has a heading `### 8.3 Error reports`");
    let section_8_2 = lines
        .iter()
        .position(|l| l.starts_with("### 8.2"))
        .expect("§8.2 keeps its heading");
    assert!(section_8_2 < start, "§8.3 must come after §8.2");
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## ") || l.starts_with("### "))
        .map_or(lines.len(), |i| start + 1 + i);
    let rows: Vec<&str> = lines[start + 1..end]
        .iter()
        .copied()
        .filter(|l| l.trim_start().starts_with('|'))
        .collect();
    let missing: Vec<&str> = ALL_CODES
        .iter()
        .copied()
        .filter(|code| {
            let ticked = format!("`{code}`");
            !rows.iter().any(|row| row.contains(&ticked))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "codes without a row in guide §8.3: {missing:?}"
    );
}
