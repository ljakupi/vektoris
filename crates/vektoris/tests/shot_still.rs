//! `load_shot` and `render_shot_still` (issue #23, AC1–AC4).
//!
//! Shots come from `tests/e2e/cases/` or are written into temp dirs by the test. The
//! one-entry catalog is built with `ingest_pack` from the CC0-1.0 conformance model
//! `BoxVertexColors.glb` (see `tests/conformance/LICENSES.md`), as `fixture_catalog` in
//! `crates/vektoris-scene/tests/build_scene.rs`. `Box.glb` (CC BY 4.0, Cesium) is copied
//! into a temp dir at test time only.
//!
//! Render checks are analytic: image size, a corner pixel probe against the shot's
//! `background`, and counts of pixels that differ from the background. These tests need a
//! GPU (development machine, Metal), like `render_gltf.rs`.

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vektoris::{
    BuildError, CameraError, Error, ErrorReport, RgbaImage, SchemaError, Shading, ShotStillOptions,
    load_shot, render_shot_still,
};
use vektoris_assets::ingest::ingest_pack;
use vektoris_testkit::paths::fixture;

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// `background` of `tests/e2e/cases/primitives_only/shot.json` (`"#203040"`).
const PRIMITIVES_BG: [u8; 3] = [0x20, 0x30, 0x40];

fn case_shot(case: &str) -> PathBuf {
    fixture(format!("e2e/cases/{case}/shot.json"))
}

/// Largest per-channel RGB difference between a pixel and `rgb`.
fn channel_delta(pixel: &image::Rgba<u8>, rgb: [u8; 3]) -> u8 {
    (0..3)
        .map(|i| pixel.0[i].abs_diff(rgb[i]))
        .max()
        .unwrap_or(0)
}

/// Pixels that differ from `rgb` by more than 8 in some channel, within columns
/// `x_from..x_to`.
fn differing_in_columns(image: &RgbaImage, rgb: [u8; 3], x_from: u32, x_to: u32) -> u64 {
    image
        .enumerate_pixels()
        .filter(|(x, _, p)| *x >= x_from && *x < x_to && channel_delta(p, rgb) > 8)
        .count() as u64
}

fn differing(image: &RgbaImage, rgb: [u8; 3]) -> u64 {
    differing_in_columns(image, rgb, 0, image.width())
}

/// AC4: a report serialises to an object with exactly `code`, `message`, `details`, and
/// `details` is an object.
fn assert_report_shape(report: &ErrorReport) {
    let value = serde_json::to_value(report).expect("ErrorReport serialises");
    let object = value.as_object().expect("report is a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["code", "details", "message"],
        "report keys of {value}"
    );
    assert!(
        object["details"].is_object(),
        "details must be an object: {value}"
    );
    assert!(
        !report.code.is_empty()
            && report
                .code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
        "code must be SCREAMING_SNAKE_CASE: {:?}",
        report.code
    );
    assert!(!report.message.is_empty(), "message must not be empty");
}

fn codes(error: &Error) -> Vec<String> {
    error.report().into_iter().map(|r| r.code).collect()
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write fixture file");
    path
}

/// A temp-dir catalog with one entry, `furniture/crate_cube` (tags `crate`, `box`),
/// ingested from `BoxVertexColors.glb` (a unit cube).
struct FixtureCatalog {
    _staging: TempDir,
    _manifests: TempDir,
    root: TempDir,
}

fn fixture_catalog() -> FixtureCatalog {
    let staging = tempfile::tempdir().expect("staging dir");
    let manifests = tempfile::tempdir().expect("manifest dir");
    let root = tempfile::tempdir().expect("catalog dir");
    std::fs::create_dir_all(root.path().join("core")).expect("create core");
    write(
        root.path(),
        "index.json",
        "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
    );
    std::fs::copy(
        fixture("conformance/BoxVertexColors/BoxVertexColors.glb"),
        staging.path().join("crate.glb"),
    )
    .expect("stage crate");
    let manifest = write(
        manifests.path(),
        "fixture_pack.json",
        r##"{
  "pack": "fixture_pack",
  "source": "khronos",
  "license": {
    "spdx": "CC0-1.0",
    "author": "Marco Hutter",
    "source_name": "Khronos glTF-Sample-Assets",
    "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
  },
  "normalize": { "scale": 1.0, "up": "+y", "forward": "+z" },
  "files": [
    { "path": "crate.glb", "id": "furniture/crate_cube", "tags": ["crate", "box"], "description": "Unit crate cube" }
  ]
}
"##,
    );
    if let Err(e) = ingest_pack(&manifest, staging.path(), root.path()) {
        panic!("ingesting the fixture pack failed: {e}");
    }
    FixtureCatalog {
        _staging: staging,
        _manifests: manifests,
        root,
    }
}

fn with_catalog(catalog: &FixtureCatalog) -> ShotStillOptions {
    ShotStillOptions {
        time_s: 0.0,
        shading: Shading::Flat,
        catalog: Some(catalog.root.path().to_path_buf()),
    }
}

// ---------------------------------------------------------------------------------------
// Interface sketch: defaults
// ---------------------------------------------------------------------------------------

// Interface sketch: `ShotStillOptions::default()` is time 0, flat shading, bundled catalog.
#[test]
fn shot_still_options_default_is_time_zero_flat_bundled() {
    let d = ShotStillOptions::default();
    assert_eq!(d.time_s, 0.0);
    assert_eq!(d.shading, Shading::Flat);
    assert_eq!(d.catalog, None);
}

// ---------------------------------------------------------------------------------------
// AC1: shot render
// ---------------------------------------------------------------------------------------

// AC1: the `primitives_only` case renders at its output size (320×240); the corner pixel
// is the shot's background `#203040` (±2) and ≥ 10 % of the pixels differ from it by > 8.
#[test]
fn primitives_only_renders_at_output_size_with_background_and_content() {
    let image = render_shot_still(&case_shot("primitives_only"), &ShotStillOptions::default())
        .expect("primitives_only renders");
    assert_eq!(image.dimensions(), (320, 240), "shot output size");
    let corner = image.get_pixel(0, 0);
    assert!(
        channel_delta(corner, PRIMITIVES_BG) <= 2,
        "corner pixel {:?} is not the shot background #203040",
        corner.0
    );
    let share = differing(&image, PRIMITIVES_BG) as f64 / f64::from(320 * 240);
    assert!(
        share >= 0.10,
        "only {share:.4} of the pixels differ from the background (need ≥ 0.10)"
    );
}

// AC1: a shot with a `file:` asset (resolved next to the shot file) and a `catalog:`
// asset from the catalog given in `ShotStillOptions::catalog` renders at its output size
// (200×150) with both objects visible: the file box left of the image centre, the catalog
// crate right of it (camera on the +Z axis looking at the origin, boxes at x = ∓0.8 m).
#[test]
fn file_and_catalog_assets_render_with_explicit_catalog() {
    let catalog = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    std::fs::copy(
        fixture("conformance/Box/Box.glb"),
        dir.path().join("Box.glb"),
    )
    .expect("copy Box.glb");
    let shot = write(
        dir.path(),
        "assets.json",
        r##"{
  "shot": "file_and_catalog",
  "duration_s": 2.0,
  "fps": 24,
  "output": { "width_px": 200, "height_px": 150 },
  "set": [
    { "id": "file_box", "asset": "file:Box.glb", "position_m": [-0.8, 0.0, 0.0] },
    { "id": "catalog_crate", "asset": "catalog:furniture/crate_cube", "position_m": [0.8, 0.0, 0.0] }
  ],
  "camera": { "position_m": [0.0, 1.5, 4.5], "look_at": [0.0, 0.5, 0.0] },
  "background": "#203040"
}
"##,
    );
    let image = render_shot_still(&shot, &with_catalog(&catalog))
        .unwrap_or_else(|e| panic!("render failed: {e} ({:?})", codes(&e)));
    assert_eq!(image.dimensions(), (200, 150), "shot output size");
    assert!(
        channel_delta(image.get_pixel(0, 0), PRIMITIVES_BG) <= 2,
        "corner pixel {:?} is not the shot background",
        image.get_pixel(0, 0).0
    );
    let left = differing_in_columns(&image, PRIMITIVES_BG, 0, 100);
    let right = differing_in_columns(&image, PRIMITIVES_BG, 100, 200);
    assert!(
        left >= 300,
        "file box not visible in the left half ({left} px)"
    );
    assert!(
        right >= 300,
        "catalog crate not visible in the right half ({right} px)"
    );
}

// ---------------------------------------------------------------------------------------
// AC2: missing assets and invalid shots
// ---------------------------------------------------------------------------------------

// AC2: two unknown catalog IDs give `Error::AssetsMissing` with both, in shot order
// (`zebra_prop` before `apple_prop`, not sorted); the reports are two `ASSET_MISSING`
// with `object_id`, `reference` and a `candidates` array, non-empty for
// `crate_large` (shares the token `crate` with `furniture/crate_cube`).
#[test]
fn unknown_catalog_ids_report_asset_missing_in_shot_order() {
    let catalog = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    let shot = write(
        dir.path(),
        "missing.json",
        r#"{
  "shot": "two_missing",
  "duration_s": 2.0,
  "fps": 24,
  "output": { "width_px": 160, "height_px": 120 },
  "set": [
    { "id": "zebra_prop", "asset": "catalog:furniture/crate_large" },
    { "id": "apple_prop", "asset": "catalog:furniture/qqq_zzz" }
  ],
  "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 0.5, 0.0] }
}
"#,
    );
    let error = render_shot_still(&shot, &with_catalog(&catalog))
        .expect_err("unknown catalog IDs must fail");
    match &error {
        Error::AssetsMissing(missing) => {
            assert_eq!(missing.len(), 2, "both missing IDs listed: {missing:?}");
            assert_eq!(missing[0].object_id, "zebra_prop");
            assert_eq!(missing[1].object_id, "apple_prop");
        }
        other => panic!("expected Error::AssetsMissing, got {other:?}"),
    }
    let reports = error.report();
    assert_eq!(
        reports.len(),
        2,
        "one report per missing asset: {reports:?}"
    );
    let expected = [
        ("zebra_prop", "catalog:furniture/crate_large"),
        ("apple_prop", "catalog:furniture/qqq_zzz"),
    ];
    for (report, (object_id, reference)) in reports.iter().zip(expected) {
        assert_report_shape(report);
        assert_eq!(report.code, "ASSET_MISSING");
        assert_eq!(report.details["object_id"], object_id, "{report:?}");
        assert_eq!(report.details["reference"], reference, "{report:?}");
        assert!(
            report.details["candidates"].is_array(),
            "candidates must be an array: {report:?}"
        );
    }
    let candidates = reports[0].details["candidates"]
        .as_array()
        .expect("candidates array");
    assert!(
        candidates.iter().any(|c| c["id"] == "furniture/crate_cube"),
        "crate_large must suggest furniture/crate_cube: {candidates:?}"
    );
}

// AC2: `fps: 23` and `set[0].id: "Bad-Id"` give `Error::Invalid`; reports in issue order
// (paths sorted as strings: `fps` < `set[0].id`) with `details.path` and `details.fix`.
#[test]
fn invalid_shot_reports_schema_codes_with_path_and_fix() {
    let path = case_shot("invalid_shot");
    for (label, result) in [
        ("load_shot", load_shot(&path).map(|_| ())),
        (
            "render_shot_still",
            render_shot_still(&path, &ShotStillOptions::default()).map(|_| ()),
        ),
    ] {
        let error = result.expect_err("invalid shot must fail");
        assert!(
            matches!(&error, Error::Invalid(issues) if issues.len() == 2),
            "{label}: expected Error::Invalid with 2 issues, got {error:?}"
        );
        let reports = error.report();
        let got: Vec<&str> = reports.iter().map(|r| r.code.as_str()).collect();
        assert_eq!(got, ["UNSUPPORTED_FPS", "INVALID_ID"], "{label}");
        for (report, path) in reports.iter().zip(["fps", "set[0].id"]) {
            assert_report_shape(report);
            assert_eq!(report.details["path"], path, "{label}: {report:?}");
            let fix = report.details["fix"].as_str().unwrap_or("");
            assert!(!fix.is_empty(), "{label}: details.fix missing: {report:?}");
        }
    }
}

// AC2: a nonexistent shot path is `SHOT_UNREADABLE` (`Error::Schema(SchemaError::Io)`).
#[test]
fn nonexistent_shot_is_shot_unreadable() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("does_not_exist.json");
    for (label, result) in [
        ("load_shot", load_shot(&path).map(|_| ())),
        (
            "render_shot_still",
            render_shot_still(&path, &ShotStillOptions::default()).map(|_| ()),
        ),
    ] {
        let error = result.expect_err("missing shot must fail");
        assert!(
            matches!(&error, Error::Schema(SchemaError::Io { .. })),
            "{label}: expected Error::Schema(SchemaError::Io), got {error:?}"
        );
        let reports = error.report();
        assert_eq!(reports.len(), 1, "{label}: {reports:?}");
        assert_report_shape(&reports[0]);
        assert_eq!(reports[0].code, "SHOT_UNREADABLE", "{label}");
        assert_eq!(reports[0].details, serde_json::json!({}), "{label}");
    }
}

// AC2: a JSON syntax error is `SHOT_PARSE_ERROR`.
#[test]
fn json_syntax_error_is_shot_parse_error() {
    let dir = tempfile::tempdir().expect("dir");
    let path = write(dir.path(), "broken.json", "{ \"shot\": \"broken\", \n");
    for (label, result) in [
        ("load_shot", load_shot(&path).map(|_| ())),
        (
            "render_shot_still",
            render_shot_still(&path, &ShotStillOptions::default()).map(|_| ()),
        ),
    ] {
        let error = result.expect_err("broken JSON must fail");
        assert!(
            matches!(&error, Error::Schema(SchemaError::Syntax { .. })),
            "{label}: expected Error::Schema(SchemaError::Syntax), got {error:?}"
        );
        let reports = error.report();
        assert_eq!(reports.len(), 1, "{label}: {reports:?}");
        assert_report_shape(&reports[0]);
        assert_eq!(reports[0].code, "SHOT_PARSE_ERROR", "{label}");
        assert_eq!(reports[0].details, serde_json::json!({}), "{label}");
    }
}

// ---------------------------------------------------------------------------------------
// AC3: camera build errors and time range
// ---------------------------------------------------------------------------------------

// AC3: a camera positioned at its look-at point is
// `Error::Build(BuildError::Camera(CameraError::DegenerateLookAt))`, code
// `DEGENERATE_LOOK_AT`, empty details.
#[test]
fn camera_at_look_at_point_is_degenerate_look_at() {
    let error = render_shot_still(
        &case_shot("degenerate_camera"),
        &ShotStillOptions::default(),
    )
    .expect_err("degenerate camera must fail");
    assert!(
        matches!(
            &error,
            Error::Build(BuildError::Camera(CameraError::DegenerateLookAt))
        ),
        "expected Error::Build(BuildError::Camera(DegenerateLookAt)), got {error:?}"
    );
    let reports = error.report();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_report_shape(&reports[0]);
    assert_eq!(reports[0].code, "DEGENERATE_LOOK_AT");
    assert_eq!(reports[0].details, serde_json::json!({}));
}

// AC3: `time_s` of −1, NaN, +∞ or exactly `duration_s` (2.0, the interval is half-open)
// is `Error::InvalidTime { time_s, duration_s: 2.0 }`, code `INVALID_TIME`.
#[test]
fn out_of_range_time_is_invalid_time() {
    let path = case_shot("primitives_only");
    for time_s in [-1.0, f64::NAN, f64::INFINITY, 2.0] {
        let options = ShotStillOptions {
            time_s,
            ..ShotStillOptions::default()
        };
        let error = render_shot_still(&path, &options).expect_err("out-of-range time must fail");
        match &error {
            Error::InvalidTime {
                time_s: got,
                duration_s,
            } => {
                assert!(
                    got.to_bits() == time_s.to_bits(),
                    "time_s {got} reported for requested {time_s}"
                );
                assert_eq!(*duration_s, 2.0, "duration_s of the shot");
            }
            other => panic!("time_s {time_s}: expected Error::InvalidTime, got {other:?}"),
        }
        let reports = error.report();
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert_report_shape(&reports[0]);
        assert_eq!(reports[0].code, "INVALID_TIME", "time_s {time_s}");
    }
    // details carry both numbers.
    let options = ShotStillOptions {
        time_s: -1.0,
        ..ShotStillOptions::default()
    };
    let error = render_shot_still(&path, &options).expect_err("negative time must fail");
    assert_eq!(
        error.report()[0].details,
        serde_json::json!({ "time_s": -1.0, "duration_s": 2.0 })
    );
}

// AC3 (counterpart): a time inside `[0, duration_s)` renders (static scene).
#[test]
fn time_inside_duration_renders() {
    let options = ShotStillOptions {
        time_s: 1.5,
        shading: Shading::Clay,
        catalog: None,
    };
    let image = render_shot_still(&case_shot("primitives_only"), &options)
        .expect("time 1.5 s of a 2 s shot renders");
    assert_eq!(image.dimensions(), (320, 240));
}
