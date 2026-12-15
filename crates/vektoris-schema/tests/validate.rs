//! Integration tests for semantic validation (issue #13, acceptance criteria 1-4 and 6).
//!
//! Expected codes and paths are written by hand from the issue's rule list. Rules the
//! issue leaves open are fixed here (and documented in `docs/agent-guide.md` 8.1):
//!
//! - Paths: a single field is reported at its own path (`set[0].color`,
//!   `output.width_px`, `camera.near_m`, `lighting.lights[0].direction`); a problem that
//!   involves several fields of one entry is reported at the entry (`set[0]` for
//!   `SET_SOURCE_COUNT`, `cast[0]` for `CONFLICTING_ROTATION`); an opening at
//!   `set[i].openings[j]`. `DUPLICATE_ID` is reported at the `id` of every later
//!   occurrence (set entries first, then cast; one ID namespace for set and cast).
//! - `NON_FINITE_NUMBER` takes precedence: a NaN or infinite value produces only that
//!   code at its field (no `INVALID_LENS`, no duration code, ...).
//! - `INVALID_SIZE`: every component of `size_m` must be > 0, except for the `plane`
//!   primitive and the `ground` generator, whose height `size_m[1]` must be exactly 0
//!   (their x and z must be > 0). Reported at `set[i].size_m`.
//! - `OPENING_OUTSIDE_WALL`: the room is centred on its `position_m`; north/south walls
//!   run along X (length `size_m[0]`), east/west walls along Z (length `size_m[2]`).
//!   The opening `[offset_m − width_m/2, offset_m + width_m/2]` must lie within
//!   `[−length/2, length/2]`, and `[sill_m, sill_m + height_m]` within
//!   `[0, size_m[1]]` (sill default: door 0.0, window 0.9). Touching an edge is allowed.
//! - `INVALID_LENS` for `near_m >= far_m` is reported at `camera.near_m`.
//! - Output sizes 1..=8192 are valid.
//! - When the source count is not exactly one, source-dependent checks are skipped.

use std::path::{Path, PathBuf};

use vektoris_core::time::SUPPORTED_FPS;
use vektoris_schema::{
    LoadError, SchemaError, SchemaIssue, Shot, load_json, load_path, load_ron, parse_json,
    parse_path, validate,
};

const ALL_CODES: &[&str] = &[
    "UNSUPPORTED_FORMAT_VERSION",
    "INVALID_ID",
    "DUPLICATE_ID",
    "UNSUPPORTED_FPS",
    "NON_POSITIVE_DURATION",
    "FRACTIONAL_FRAME_COUNT",
    "DURATION_TOO_LONG",
    "INVALID_OUTPUT_SIZE",
    "NON_FINITE_NUMBER",
    "CONFLICTING_ROTATION",
    "SET_SOURCE_COUNT",
    "MISSING_SIZE",
    "INVALID_SIZE",
    "UNEXPECTED_FIELD_FOR_SOURCE",
    "OPENING_OUTSIDE_WALL",
    "INVALID_COLOR",
    "INVALID_SCALE",
    "INVALID_LENS",
    "UNKNOWN_LOOK_AT_TARGET",
    "ZERO_LIGHT_DIRECTION",
];

/// (fixture file in `fixtures/invalid/`, expected code, expected path).
const FIXTURE_TABLE: &[(&str, &str, &str)] = &[
    (
        "UNSUPPORTED_FORMAT_VERSION.json",
        "UNSUPPORTED_FORMAT_VERSION",
        "format_version",
    ),
    ("INVALID_ID.json", "INVALID_ID", "set[0].id"),
    ("DUPLICATE_ID.json", "DUPLICATE_ID", "set[1].id"),
    ("UNSUPPORTED_FPS.json", "UNSUPPORTED_FPS", "fps"),
    (
        "NON_POSITIVE_DURATION.json",
        "NON_POSITIVE_DURATION",
        "duration_s",
    ),
    (
        "FRACTIONAL_FRAME_COUNT.json",
        "FRACTIONAL_FRAME_COUNT",
        "duration_s",
    ),
    ("DURATION_TOO_LONG.json", "DURATION_TOO_LONG", "duration_s"),
    (
        "INVALID_OUTPUT_SIZE.json",
        "INVALID_OUTPUT_SIZE",
        "output.width_px",
    ),
    (
        "NON_FINITE_NUMBER.ron",
        "NON_FINITE_NUMBER",
        "camera.position_m",
    ),
    (
        "CONFLICTING_ROTATION.json",
        "CONFLICTING_ROTATION",
        "cast[0]",
    ),
    ("SET_SOURCE_COUNT.json", "SET_SOURCE_COUNT", "set[0]"),
    ("MISSING_SIZE.json", "MISSING_SIZE", "set[0].size_m"),
    ("INVALID_SIZE.json", "INVALID_SIZE", "set[0].size_m"),
    (
        "UNEXPECTED_FIELD_FOR_SOURCE.json",
        "UNEXPECTED_FIELD_FOR_SOURCE",
        "set[0].color",
    ),
    (
        "OPENING_OUTSIDE_WALL.json",
        "OPENING_OUTSIDE_WALL",
        "set[0].openings[0]",
    ),
    ("INVALID_COLOR.json", "INVALID_COLOR", "set[0].color"),
    ("INVALID_SCALE.json", "INVALID_SCALE", "set[0].scale"),
    (
        "INVALID_LENS.json",
        "INVALID_LENS",
        "camera.focal_length_mm",
    ),
    (
        "UNKNOWN_LOOK_AT_TARGET.json",
        "UNKNOWN_LOOK_AT_TARGET",
        "camera.look_at",
    ),
    (
        "ZERO_LIGHT_DIRECTION.json",
        "ZERO_LIGHT_DIRECTION",
        "lighting.lights[0].direction",
    ),
];

const CAMERA: &str = r#""camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] }"#;

/// Additional inline cases: (label, shot JSON, expected code, expected path).
fn inline_cases() -> Vec<(&'static str, String, &'static str, &'static str)> {
    vec![
        (
            "invalid shot id",
            format!(r#"{{ "shot": "Kitchen", "duration_s": 2.0, "fps": 24, {CAMERA} }}"#),
            "INVALID_ID",
            "shot",
        ),
        (
            "invalid cast id",
            body(r#""cast": [ { "id": "alex_", "asset": "catalog:characters/person_01" } ]"#),
            "INVALID_ID",
            "cast[0].id",
        ),
        (
            "set and cast share one id namespace",
            body(
                r#""set": [ { "id": "alex", "primitive": "box", "size_m": [1.0, 1.0, 1.0] } ],
                   "cast": [ { "id": "alex", "asset": "catalog:characters/person_01" } ]"#,
            ),
            "DUPLICATE_ID",
            "cast[0].id",
        ),
        (
            "fps 0",
            format!(r#"{{ "shot": "s", "duration_s": 2.0, "fps": 0, {CAMERA} }}"#),
            "UNSUPPORTED_FPS",
            "fps",
        ),
        (
            "zero duration",
            format!(r#"{{ "shot": "s", "duration_s": 0.0, "fps": 24, {CAMERA} }}"#),
            "NON_POSITIVE_DURATION",
            "duration_s",
        ),
        (
            "0.5 s at 25 fps is 12.5 frames",
            format!(r#"{{ "shot": "s", "duration_s": 0.5, "fps": 25, {CAMERA} }}"#),
            "FRACTIONAL_FRAME_COUNT",
            "duration_s",
        ),
        (
            "output height above 8192",
            body(r#""output": { "width_px": 1280, "height_px": 8193 }"#),
            "INVALID_OUTPUT_SIZE",
            "output.height_px",
        ),
        (
            "set entry with both yaw and rotation",
            body(
                r#""set": [ { "id": "crate", "primitive": "box", "size_m": [1.0, 1.0, 1.0],
                              "yaw_deg": 10.0, "rotation_deg": [0.0, 10.0, 0.0] } ]"#,
            ),
            "CONFLICTING_ROTATION",
            "set[0]",
        ),
        (
            "asset and primitive together",
            body(
                r#""set": [ { "id": "crate", "asset": "catalog:props/crate_01",
                              "primitive": "box", "size_m": [1.0, 1.0, 1.0] } ]"#,
            ),
            "SET_SOURCE_COUNT",
            "set[0]",
        ),
        (
            "generator without size",
            body(r#""set": [ { "id": "floor", "generator": "ground" } ]"#),
            "MISSING_SIZE",
            "set[0].size_m",
        ),
        (
            "negative box size",
            body(r#""set": [ { "id": "crate", "primitive": "box", "size_m": [1.0, 1.0, -0.5] } ]"#),
            "INVALID_SIZE",
            "set[0].size_m",
        ),
        (
            "plane with non-zero height",
            body(
                r#""set": [ { "id": "sheet", "primitive": "plane", "size_m": [2.0, 0.1, 2.0] } ]"#,
            ),
            "INVALID_SIZE",
            "set[0].size_m",
        ),
        (
            "ground with negative depth",
            body(
                r#""set": [ { "id": "floor", "generator": "ground", "size_m": [10.0, 0.0, -10.0] } ]"#,
            ),
            "INVALID_SIZE",
            "set[0].size_m",
        ),
        (
            "room with zero height",
            body(r#""set": [ { "id": "room", "generator": "room", "size_m": [5.0, 0.0, 4.0] } ]"#),
            "INVALID_SIZE",
            "set[0].size_m",
        ),
        (
            "openings on a box",
            body(
                r#""set": [ { "id": "crate", "primitive": "box", "size_m": [1.0, 1.0, 1.0],
                              "openings": [ { "wall": "north", "kind": "door", "width_m": 0.5, "height_m": 0.5 } ] } ]"#,
            ),
            "UNEXPECTED_FIELD_FOR_SOURCE",
            "set[0].openings",
        ),
        (
            "door past the end of the south wall (x span 2.2 ± 0.5 > 2.5)",
            room(
                r#"{ "wall": "south", "kind": "door", "offset_m": 2.2, "width_m": 1.0, "height_m": 2.0 }"#,
            ),
            "OPENING_OUTSIDE_WALL",
            "set[0].openings[0]",
        ),
        (
            "window above the ceiling (default sill 0.9 + 2.0 > 2.6)",
            room(r#"{ "wall": "west", "kind": "window", "width_m": 1.0, "height_m": 2.0 }"#),
            "OPENING_OUTSIDE_WALL",
            "set[0].openings[0]",
        ),
        (
            "door higher than the room (sill 0 + 2.7 > 2.6)",
            room(r#"{ "wall": "north", "kind": "door", "width_m": 1.0, "height_m": 2.7 }"#),
            "OPENING_OUTSIDE_WALL",
            "set[0].openings[0]",
        ),
        (
            "window with negative sill",
            room(
                r#"{ "wall": "north", "kind": "window", "width_m": 1.0, "height_m": 1.0, "sill_m": -0.1 }"#,
            ),
            "OPENING_OUTSIDE_WALL",
            "set[0].openings[0]",
        ),
        (
            "short background colour",
            body(r##""background": "#12345""##),
            "INVALID_COLOR",
            "background",
        ),
        (
            "ambient colour name",
            body(r#""lighting": { "ambient": { "color": "white", "intensity": 0.3 } }"#),
            "INVALID_COLOR",
            "lighting.ambient.color",
        ),
        (
            "light colour with non-hex digits",
            body(
                r##""lighting": { "lights": [ { "type": "directional", "direction": [0.0, -1.0, 0.0],
                                               "color": "#gg0000", "intensity": 1.0 } ] }"##,
            ),
            "INVALID_COLOR",
            "lighting.lights[0].color",
        ),
        (
            "negative cast scale",
            body(
                r#""cast": [ { "id": "alex", "asset": "catalog:characters/person_01", "scale": -1.0 } ]"#,
            ),
            "INVALID_SCALE",
            "cast[0].scale",
        ),
        (
            "zero sensor height",
            camera(r#""sensor_mm": [36.0, 0.0]"#),
            "INVALID_LENS",
            "camera.sensor_mm",
        ),
        (
            "negative sensor width",
            camera(r#""sensor_mm": [-36.0, 24.0]"#),
            "INVALID_LENS",
            "camera.sensor_mm",
        ),
        (
            "zero near plane",
            camera(r#""near_m": 0.0"#),
            "INVALID_LENS",
            "camera.near_m",
        ),
        (
            "negative far plane",
            camera(r#""far_m": -5.0"#),
            "INVALID_LENS",
            "camera.far_m",
        ),
        (
            "near beyond far",
            camera(r#""near_m": 10.0, "far_m": 5.0"#),
            "INVALID_LENS",
            "camera.near_m",
        ),
        (
            "near equal to far",
            camera(r#""near_m": 5.0, "far_m": 5.0"#),
            "INVALID_LENS",
            "camera.near_m",
        ),
        (
            "tiny light direction (length 1e-7)",
            body(
                r#""lighting": { "lights": [ { "type": "directional", "direction": [1e-7, 0.0, 0.0], "intensity": 1.0 } ] }"#,
            ),
            "ZERO_LIGHT_DIRECTION",
            "lighting.lights[0].direction",
        ),
    ]
}

/// A valid shot header plus the default camera and `extra` top-level fields.
fn body(extra: &str) -> String {
    format!(r#"{{ "shot": "inline", "duration_s": 2.0, "fps": 24, {CAMERA}, {extra} }}"#)
}

/// A valid shot whose camera has the extra lens fields `lens`.
fn camera(lens: &str) -> String {
    format!(
        r#"{{ "shot": "inline", "duration_s": 2.0, "fps": 24,
             "camera": {{ "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0], {lens} }} }}"#
    )
}

/// A valid shot with one 5 × 2.6 × 4 m room holding the given opening.
fn room(opening: &str) -> String {
    body(&format!(
        r#""set": [ {{ "id": "room", "generator": "room", "size_m": [5.0, 2.6, 4.0],
                       "openings": [ {opening} ] }} ]"#
    ))
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn invalid_fixture(name: &str) -> Shot {
    let path = fixture_path("invalid").join(name);
    parse_path(&path).unwrap_or_else(|e| panic!("fixture {name} does not parse: {e}"))
}

fn parse(label: &str, json: &str) -> Shot {
    parse_json(json).unwrap_or_else(|e| panic!("case {label:?} does not parse: {e}"))
}

fn issues_of(label: &str, shot: &Shot) -> Vec<SchemaIssue> {
    match validate(shot) {
        Ok(_) => panic!("case {label:?}: expected issues, validation passed"),
        Err(issues) => issues,
    }
}

fn codes_and_paths(issues: &[SchemaIssue]) -> Vec<(&'static str, String)> {
    issues.iter().map(|i| (i.code, i.path.clone())).collect()
}

fn assert_exactly(label: &str, shot: &Shot, code: &'static str, path: &str) {
    let issues = issues_of(label, shot);
    assert_eq!(
        codes_and_paths(&issues),
        vec![(code, path.to_owned())],
        "case {label:?}: full issue list {issues:#?}"
    );
}

// AC1: every listed code has a fixture `fixtures/invalid/<CODE>.json` (or `.ron` where
// JSON cannot express the value), the table covers every code, and each fixture
// produces exactly its code at the expected path (table-driven).
#[test]
fn each_invalid_fixture_reports_exactly_its_code_at_its_path() {
    for code in ALL_CODES {
        let json = fixture_path("invalid").join(format!("{code}.json"));
        let ron = fixture_path("invalid").join(format!("{code}.ron"));
        assert!(
            json.is_file() || ron.is_file(),
            "missing fixture for {code}"
        );
        assert!(
            FIXTURE_TABLE.iter().any(|(_, c, _)| c == code),
            "{code} is not in the fixture table"
        );
    }
    assert_eq!(FIXTURE_TABLE.len(), ALL_CODES.len());
    for (file, code, path) in FIXTURE_TABLE {
        let shot = invalid_fixture(file);
        assert_exactly(file, &shot, code, path);
    }
}

// AC1: further cases per code (other fields, other entries, geometry variants).
#[test]
fn inline_cases_report_exactly_their_code_at_their_path() {
    for (label, json, code, path) in inline_cases() {
        let shot = parse(label, &json);
        assert_exactly(label, &shot, code, path);
    }
}

// AC1: DURATION_TOO_LONG uses 1e9 s at 24 fps (2.4e10 frames, a whole number above
// u32::MAX), which must not be reported as a fractional frame count.
#[test]
fn duration_too_long_is_not_reported_as_fractional() {
    let shot = invalid_fixture("DURATION_TOO_LONG.json");
    assert_eq!(shot.duration_s, 1e9);
    assert_eq!(shot.fps, 24);
    let issues = issues_of("DURATION_TOO_LONG", &shot);
    assert!(
        issues.iter().all(|i| i.code != "FRACTIONAL_FRAME_COUNT"),
        "{issues:#?}"
    );
}

// AC1: a NaN or infinite duration is NON_FINITE_NUMBER and no other duration code.
#[test]
fn non_finite_duration_is_only_non_finite_number() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut shot = parse("minimal", &body(r#""set": []"#));
        shot.duration_s = value;
        assert_exactly(
            &format!("duration_s = {value}"),
            &shot,
            "NON_FINITE_NUMBER",
            "duration_s",
        );
    }
}

// AC1: NON_FINITE_NUMBER takes precedence over the lens rule (no INVALID_LENS for NaN).
#[test]
fn non_finite_lens_value_is_only_non_finite_number() {
    let mut shot = parse("lens", &body(r#""set": []"#));
    shot.camera.near_m = f32::NAN;
    assert_exactly("near_m = NaN", &shot, "NON_FINITE_NUMBER", "camera.near_m");
    let mut shot = parse("lens", &body(r#""set": []"#));
    shot.camera.focal_length_mm = f32::INFINITY;
    assert_exactly(
        "focal_length_mm = inf",
        &shot,
        "NON_FINITE_NUMBER",
        "camera.focal_length_mm",
    );
}

// AC1: INVALID_ID messages carry the reason from `vektoris_core::id::IdError`.
#[test]
fn invalid_id_message_includes_the_core_reason() {
    let issues = issues_of("INVALID_ID", &invalid_fixture("INVALID_ID.json"));
    assert!(
        issues[0]
            .message
            .contains("must start with a lowercase letter a-z"),
        "{:?}",
        issues[0].message
    );
    let json = format!(r#"{{ "shot": "kitchen__intro", "duration_s": 2.0, "fps": 24, {CAMERA} }}"#);
    let issues = issues_of("double underscore", &parse("double underscore", &json));
    assert!(
        issues[0]
            .message
            .contains("must not contain consecutive underscores"),
        "{:?}",
        issues[0].message
    );
}

// AC1: the UNSUPPORTED_FPS fix hint lists every supported frame rate.
#[test]
fn unsupported_fps_fix_lists_supported_rates() {
    let issues = issues_of("UNSUPPORTED_FPS", &invalid_fixture("UNSUPPORTED_FPS.json"));
    for fps in SUPPORTED_FPS {
        assert!(
            issues[0].fix.contains(&fps.to_string()),
            "fix {:?} does not list {fps}",
            issues[0].fix
        );
    }
}

// AC1 (boundaries): values just inside each rule are valid, so the rules are not
// stricter than documented.
#[test]
fn boundary_cases_are_valid() {
    let cases = [
        (
            "output 1 x 1",
            body(r#""output": { "width_px": 1, "height_px": 1 }"#),
        ),
        (
            "output 8192 x 8192",
            body(r#""output": { "width_px": 8192, "height_px": 8192 }"#),
        ),
        (
            "plane and ground with zero height",
            body(
                r#""set": [ { "id": "sheet", "primitive": "plane", "size_m": [2.0, 0.0, 2.0] },
                            { "id": "floor", "generator": "ground", "size_m": [10.0, 0.0, 10.0] } ]"#,
            ),
        ),
        (
            "north window 4.5 m wide fits the 5 m north wall (X)",
            room(r#"{ "wall": "north", "kind": "window", "width_m": 4.5, "height_m": 1.0 }"#),
        ),
        (
            "east window 3.8 m wide fits the 4 m east wall (Z)",
            room(r#"{ "wall": "east", "kind": "window", "width_m": 3.8, "height_m": 1.0 }"#),
        ),
        (
            "door touching the wall end and the ceiling",
            room(
                r#"{ "wall": "south", "kind": "door", "offset_m": 2.0, "width_m": 1.0, "height_m": 2.6 }"#,
            ),
        ),
        (
            "window with sill 0.5 + height 2.1 reaching the ceiling",
            room(
                r#"{ "wall": "west", "kind": "window", "offset_m": -1.5, "width_m": 1.0, "height_m": 2.1, "sill_m": 0.5 }"#,
            ),
        ),
        (
            "light direction of length 1e-5",
            body(
                r#""lighting": { "lights": [ { "type": "directional", "direction": [0.0, -1e-5, 0.0], "intensity": 1.0 } ] }"#,
            ),
        ),
        (
            "look_at names a cast object; asset entry without size",
            r#"{ "shot": "inline", "duration_s": 0.04, "fps": 25,
                 "set": [ { "id": "chair", "asset": "catalog:furniture/chair_wood_01", "yaw_deg": 30.0 } ],
                 "cast": [ { "id": "alex", "asset": "catalog:characters/person_01", "scale": 0.01 } ],
                 "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": "alex",
                             "near_m": 0.001, "far_m": 0.002, "sensor_mm": [0.1, 0.1], "focal_length_mm": 0.5 } }"#
                .to_owned(),
        ),
        (
            "look_at names a set object; all colours valid",
            body(
                r##""set": [ { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5], "color": "#A0b1C2" } ],
                    "background": "#000000",
                    "lighting": { "ambient": { "color": "#ffffff", "intensity": 0.2 } }"##,
            )
            .replace(r#""look_at": [0.0, 1.0, 0.0]"#, r#""look_at": "crate""#),
        ),
    ];
    for (label, json) in cases {
        let shot = parse(label, &json);
        if let Err(issues) = validate(&shot) {
            panic!("case {label:?} should be valid, got {issues:#?}");
        }
    }
}

// AC2: three independent problems are all reported, sorted by path.
#[test]
fn three_independent_problems_are_all_reported_sorted_by_path() {
    let json = r#"{
        "shot": "three_problems",
        "duration_s": 2.0,
        "fps": 23,
        "set": [ { "id": "crate", "primitive": "box", "size_m": [1.0, 1.0, 1.0], "color": "blue" } ],
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": "ghost" }
    }"#;
    let issues = issues_of("three problems", &parse("three problems", json));
    assert_eq!(
        codes_and_paths(&issues),
        vec![
            ("UNKNOWN_LOOK_AT_TARGET", "camera.look_at".to_owned()),
            ("UNSUPPORTED_FPS", "fps".to_owned()),
            ("INVALID_COLOR", "set[0].color".to_owned()),
        ]
    );
}

// AC2: issues at the same path are sorted by code.
#[test]
fn issues_at_the_same_path_are_sorted_by_code() {
    // `set[0]` has two sources (SET_SOURCE_COUNT) and two rotations (CONFLICTING_ROTATION).
    let json = body(
        r#""set": [ { "id": "crate", "asset": "catalog:props/crate_01", "generator": "room",
                      "size_m": [1.0, 1.0, 1.0], "yaw_deg": 5.0, "rotation_deg": [0.0, 5.0, 0.0] } ]"#,
    );
    let issues = issues_of("same path", &parse("same path", &json));
    assert_eq!(
        codes_and_paths(&issues),
        vec![
            ("CONFLICTING_ROTATION", "set[0]".to_owned()),
            ("SET_SOURCE_COUNT", "set[0]".to_owned()),
        ]
    );
}

// AC3: the valid fixtures from #11/#12 pass and frame_count() is duration_s × fps.
#[test]
fn valid_fixtures_pass_with_correct_frame_count() {
    // (fixture, shot id, fps, frames = duration_s × fps by hand)
    let cases = [
        ("minimal.json", "minimal", 24, 48),     // 2.0 s × 24
        ("full.json", "kitchen_intro", 24, 108), // 4.5 s × 24
        ("full.ron", "kitchen_intro", 24, 108),
        ("camera_lighting.json", "lit_counter", 25, 75), // 3.0 s × 25
        ("camera_lighting.ron", "lit_counter", 25, 75),
    ];
    for (file, id, fps, frames) in cases {
        let shot = parse_path(&fixture_path(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let valid = match validate(&shot) {
            Ok(valid) => valid,
            Err(issues) => panic!("{file} should be valid, got {issues:#?}"),
        };
        assert_eq!(valid.frame_count(), frames, "{file}");
        assert_eq!(valid.frame_rate().get(), fps, "{file}");
        assert_eq!(valid.shot_id().as_str(), id, "{file}");
        assert_eq!(valid.shot(), &shot, "{file}");
    }
}

// AC3: the load helpers parse and validate in one step with a unified error.
#[test]
fn load_helpers_return_valid_shots() {
    let valid = load_path(&fixture_path("full.ron")).expect("full.ron loads");
    assert_eq!(valid.frame_count(), 108);
    let text = std::fs::read_to_string(fixture_path("camera_lighting.json")).expect("read");
    assert_eq!(load_json(&text).expect("json loads").frame_count(), 75);
    let text = std::fs::read_to_string(fixture_path("camera_lighting.ron")).expect("read");
    assert_eq!(load_ron(&text).expect("ron loads").frame_count(), 75);
}

// AC3: load errors distinguish parse failures from semantic issues.
#[test]
fn load_helpers_report_parse_and_semantic_errors() {
    match load_path(&fixture_path("invalid").join("DUPLICATE_ID.json")) {
        Err(LoadError::Invalid(issues)) => {
            assert_eq!(
                codes_and_paths(&issues),
                vec![("DUPLICATE_ID", "set[1].id".to_owned())]
            );
        }
        other => panic!("expected LoadError::Invalid, got {other:?}"),
    }
    match load_path(&fixture_path("syntax_error.json")) {
        Err(LoadError::Schema(SchemaError::Syntax { .. })) => {}
        other => panic!("expected a syntax error, got {other:?}"),
    }
    match load_json(&std::fs::read_to_string(fixture_path("misspelled_field.json")).expect("read"))
    {
        Err(LoadError::Schema(SchemaError::Field { path, .. })) => assert_eq!(path, "set[1]"),
        other => panic!("expected a field error, got {other:?}"),
    }
    let ron = "(shot: \"s\", duration_s: 2.0, fps: 30, camera: (position_m: (0.0, 1.0, 2.0), look_at: \"nobody\"))";
    match load_ron(ron) {
        Err(LoadError::Invalid(issues)) => assert_eq!(
            codes_and_paths(&issues),
            vec![("UNKNOWN_LOOK_AT_TARGET", "camera.look_at".to_owned())]
        ),
        other => panic!("expected LoadError::Invalid, got {other:?}"),
    }
}

// AC4: validate is deterministic: the same input gives an identical issue list, and the
// list is in sorted order regardless of document order.
#[test]
fn validate_is_deterministic() {
    let json = r##"{
        "shot": "Many_Problems",
        "duration_s": 1.01,
        "fps": 24,
        "output": { "width_px": 0, "height_px": 9000 },
        "set": [
            { "id": "z_last", "primitive": "box", "color": "nope", "scale": 0.0 },
            { "id": "a_first", "asset": "catalog:props/a", "color": "#ffffff" },
            { "id": "z_last", "generator": "room", "size_m": [1.0, 1.0, 1.0] }
        ],
        "cast": [ { "id": "a_first", "asset": "catalog:characters/b", "yaw_deg": 1.0, "rotation_deg": [0.0, 0.0, 0.0] } ],
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": "ghost", "near_m": 3.0, "far_m": 1.0 },
        "background": "grey",
        "lighting": { "lights": [ { "type": "directional", "direction": [0.0, 0.0, 0.0], "intensity": 1.0 } ] }
    }"##;
    let first = issues_of("many", &parse("many", json));
    for _ in 0..5 {
        let again = issues_of("many", &parse("many", json));
        assert_eq!(first, again);
    }
    let mut sorted = first.clone();
    sorted.sort();
    assert_eq!(first, sorted, "issues must be sorted by path then code");
    assert!(first.len() >= 12, "expected many issues, got {first:#?}");
}

// AC6: every issue has a non-empty message and fix.
#[test]
fn every_issue_has_message_and_fix() {
    let mut shots: Vec<(String, Shot)> = FIXTURE_TABLE
        .iter()
        .map(|(file, _, _)| ((*file).to_owned(), invalid_fixture(file)))
        .collect();
    for (label, json, _, _) in inline_cases() {
        shots.push((label.to_owned(), parse(label, &json)));
    }
    for (label, shot) in &shots {
        for issue in issues_of(label, shot) {
            assert!(
                !issue.message.trim().is_empty(),
                "{label}: empty message in {issue:?}"
            );
            assert!(
                !issue.fix.trim().is_empty(),
                "{label}: empty fix in {issue:?}"
            );
            assert!(
                ALL_CODES.contains(&issue.code),
                "{label}: unknown code {issue:?}"
            );
        }
    }
}
