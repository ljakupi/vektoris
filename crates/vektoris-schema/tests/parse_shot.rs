//! Integration tests for shot parsing (issue #11, acceptance criteria 1-7).
//!
//! Expected values are written by hand from the fixture files and the documented
//! defaults in the issue (format_version 1, output 1280×720, position_m [0,0,0],
//! scale 1, empty set/cast/openings).
//!
//! Issue #12 (AC6) made `camera` required: every fixture and inline shot now contains a
//! camera; camera defaults are those of issue #12 (35 mm, [36, 24], 0.05 m, 500 m).

use std::path::{Path, PathBuf};

use vektoris_schema::{
    AssetRef, CameraSpec, CastEntry, Format, GeneratorKind, LookAt, Opening, OpeningKind, Output,
    PrimitiveKind, SchemaError, SetEntry, Shot, Wall, parse_json, parse_path, parse_ron,
};

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn fixture(name: &str) -> String {
    let path = fixture_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read fixture {}: {e}", path.display()))
}

fn set_entry(id: &str) -> SetEntry {
    SetEntry {
        id: id.to_owned(),
        asset: None,
        primitive: None,
        generator: None,
        size_m: None,
        openings: Vec::new(),
        color: None,
        position_m: [0.0, 0.0, 0.0],
        yaw_deg: None,
        rotation_deg: None,
        scale: 1.0,
    }
}

/// A camera with the given position and aim and all lens defaults of issue #12.
fn default_lens_camera(position_m: [f32; 3], look_at: LookAt) -> CameraSpec {
    CameraSpec {
        position_m,
        look_at,
        focal_length_mm: 35.0,
        sensor_mm: [36.0, 24.0],
        near_m: 0.05,
        far_m: 500.0,
        aperture_f: None,
        focus_distance_m: None,
    }
}

/// The shot described by `fixtures/full.json` and `fixtures/full.ron`, written by hand.
fn expected_full() -> Shot {
    Shot {
        format_version: 1,
        shot: "kitchen_intro".to_owned(),
        duration_s: 4.5,
        fps: 24,
        output: Output {
            width_px: 1920,
            height_px: 1080,
        },
        set: vec![
            SetEntry {
                generator: Some(GeneratorKind::Room),
                size_m: Some([5.0, 2.75, 4.0]),
                color: Some("#d8d2c4".to_owned()),
                openings: vec![
                    Opening {
                        wall: Wall::South,
                        kind: OpeningKind::Door,
                        offset_m: 0.5,
                        width_m: 0.9,
                        height_m: 2.1,
                        sill_m: None,
                    },
                    Opening {
                        wall: Wall::East,
                        kind: OpeningKind::Window,
                        offset_m: 0.0,
                        width_m: 1.2,
                        height_m: 1.0,
                        sill_m: Some(1.0),
                    },
                ],
                ..set_entry("kitchen")
            },
            SetEntry {
                primitive: Some(PrimitiveKind::Box),
                size_m: Some([2.0, 0.9, 0.6]),
                color: Some("#8a6f4e".to_owned()),
                position_m: [0.0, 0.0, -1.5],
                rotation_deg: Some([0.0, 15.0, 0.0]),
                scale: 1.25,
                ..set_entry("counter")
            },
            SetEntry {
                asset: Some(AssetRef::Catalog {
                    category: "furniture".to_owned(),
                    name: "chair_wood_01".to_owned(),
                }),
                position_m: [1.0, 0.0, 0.5],
                yaw_deg: Some(90.0),
                ..set_entry("chair")
            },
        ],
        cast: vec![CastEntry {
            id: "robot".to_owned(),
            asset: AssetRef::File("props/robot.glb".to_owned()),
            position_m: [-1.5, 0.0, 1.0],
            yaw_deg: Some(-45.0),
            rotation_deg: None,
            scale: 0.5,
        }],
        camera: CameraSpec {
            focal_length_mm: 28.0,
            ..default_lens_camera([3.0, 1.6, 3.5], LookAt::Object("counter".to_owned()))
        },
        require_in_frame: Vec::new(),
        lighting: None,
        background: None,
    }
}

fn expect_field_error(result: Result<Shot, SchemaError>) -> (String, String) {
    match result {
        Err(SchemaError::Field { path, message }) => (path, message),
        other => panic!("expected SchemaError::Field, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC1: complete example parses from JSON and RON to equal values.

// AC1: the JSON example parses to the hand-written expected shot.
#[test]
fn full_json_parses_to_expected_shot() {
    let shot = parse_json(&fixture("full.json")).expect("full.json parses");
    assert_eq!(shot, expected_full());
}

// AC1: the equivalent RON example parses to the same shot.
#[test]
fn full_ron_parses_to_expected_shot() {
    let shot = parse_ron(&fixture("full.ron")).expect("full.ron parses");
    assert_eq!(shot, expected_full());
}

// AC1: JSON and RON give equal `Shot` values.
#[test]
fn full_json_and_ron_are_equal() {
    let json = parse_json(&fixture("full.json")).expect("full.json parses");
    let ron = parse_ron(&fixture("full.ron")).expect("full.ron parses");
    assert_eq!(json, ron);
}

// ---------------------------------------------------------------------------------------
// AC2: omitted optional fields take their documented defaults.

// AC2: header-only shot: format_version 1, output 1280×720, empty set and cast.
#[test]
fn header_defaults() {
    let shot = parse_json(&fixture("minimal.json")).expect("minimal.json parses");
    assert_eq!(
        shot,
        Shot {
            format_version: 1,
            shot: "minimal".to_owned(),
            duration_s: 2.0,
            fps: 24,
            output: Output {
                width_px: 1280,
                height_px: 720,
            },
            set: Vec::new(),
            cast: Vec::new(),
            camera: default_lens_camera([0.0, 1.6, 4.0], LookAt::Point([0.0, 1.0, 0.0])),
            require_in_frame: Vec::new(),
            lighting: None,
            background: None,
        }
    );
}

// AC2: `Output::default()` is 1280×720.
#[test]
fn output_default_is_1280_by_720() {
    assert_eq!(
        Output::default(),
        Output {
            width_px: 1280,
            height_px: 720,
        }
    );
}

// AC2: set and cast entries default position_m to [0,0,0], scale to 1, openings to empty;
// opening offset_m defaults to 0 and sill_m stays unset.
#[test]
fn entry_defaults() {
    let text = r#"{
        "shot": "defaults",
        "duration_s": 1.0,
        "fps": 30,
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] },
        "set": [
            { "id": "room", "generator": "room", "size_m": [4.0, 2.5, 3.0] },
            { "id": "walls", "generator": "room",
              "openings": [ { "wall": "north", "kind": "window", "width_m": 1.0, "height_m": 1.2 } ] }
        ],
        "cast": [ { "id": "hero", "asset": "catalog:characters/hero_01" } ]
    }"#;
    let shot = parse_json(text).expect("defaults shot parses");
    assert_eq!(shot.format_version, 1);
    assert_eq!(
        shot.output,
        Output {
            width_px: 1280,
            height_px: 720,
        }
    );
    assert_eq!(
        shot.set,
        vec![
            SetEntry {
                generator: Some(GeneratorKind::Room),
                size_m: Some([4.0, 2.5, 3.0]),
                ..set_entry("room")
            },
            SetEntry {
                generator: Some(GeneratorKind::Room),
                openings: vec![Opening {
                    wall: Wall::North,
                    kind: OpeningKind::Window,
                    offset_m: 0.0,
                    width_m: 1.0,
                    height_m: 1.2,
                    sill_m: None,
                }],
                ..set_entry("walls")
            },
        ]
    );
    assert_eq!(
        shot.cast,
        vec![CastEntry {
            id: "hero".to_owned(),
            asset: AssetRef::Catalog {
                category: "characters".to_owned(),
                name: "hero_01".to_owned(),
            },
            position_m: [0.0, 0.0, 0.0],
            yaw_deg: None,
            rotation_deg: None,
            scale: 1.0,
        }]
    );
}

// AC2: the same defaults apply when parsing RON.
#[test]
fn entry_defaults_ron() {
    let text = r#"(
        shot: "defaults",
        duration_s: 1.0,
        fps: 30,
        camera: (position_m: (0.0, 1.6, 4.0), look_at: "crate"),
        set: [ (id: "crate", primitive: Some(box)) ],
        cast: [ (id: "hero", asset: "catalog:characters/hero_01") ],
    )"#;
    let shot = parse_ron(text).expect("defaults RON shot parses");
    assert_eq!(shot.format_version, 1);
    assert_eq!(
        shot.output,
        Output {
            width_px: 1280,
            height_px: 720,
        }
    );
    assert_eq!(
        shot.set,
        vec![SetEntry {
            primitive: Some(PrimitiveKind::Box),
            ..set_entry("crate")
        }]
    );
    assert_eq!(shot.cast.len(), 1);
    assert_eq!(shot.cast[0].position_m, [0.0, 0.0, 0.0]);
    assert_eq!(shot.cast[0].scale, 1.0);
}

// ---------------------------------------------------------------------------------------
// AC3: a misspelled field fails with a field path and names the field.

// AC3: `positon_m` in set[1] -> Field { path: "set[1]", message mentions "positon_m" }.
#[test]
fn misspelled_field_reports_path_and_name() {
    let (path, message) = expect_field_error(parse_json(&fixture("misspelled_field.json")));
    assert_eq!(path, "set[1]");
    assert!(
        message.contains("positon_m"),
        "message must name the unknown field: {message}"
    );
}

// AC3: the same holds for RON input.
#[test]
fn misspelled_field_reports_path_and_name_ron() {
    let text = r#"(
        shot: "misspelled",
        duration_s: 2.0,
        fps: 24,
        camera: (position_m: (0.0, 1.6, 4.0), look_at: "crate"),
        set: [
            (id: "floor", generator: Some(ground)),
            (id: "crate", primitive: Some(box), positon_m: (1.0, 0.0, 0.0)),
        ],
    )"#;
    let (path, message) = expect_field_error(parse_ron(text));
    assert_eq!(path, "set[1]");
    assert!(
        message.contains("positon_m"),
        "message must name the unknown field: {message}"
    );
}

// AC3: an unknown top-level field is rejected too (empty path is not acceptable; the
// message names the field).
#[test]
fn unknown_top_level_field_is_rejected() {
    let text = r#"{ "shot": "a", "duration_s": 1.0, "fps": 24, "frame_rate": 24,
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] } }"#;
    let (_path, message) = expect_field_error(parse_json(text));
    assert!(
        message.contains("frame_rate"),
        "message must name the unknown field: {message}"
    );
}

// ---------------------------------------------------------------------------------------
// AC4: wrong type reports the field path; syntax errors report line and column.

// AC4: `"fps": "24"` -> Field { path: "fps" }.
#[test]
fn wrong_type_reports_field_path() {
    let text = r#"{ "shot": "a", "duration_s": 1.0, "fps": "24",
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] } }"#;
    let (path, _message) = expect_field_error(parse_json(text));
    assert_eq!(path, "fps");
}

// AC4: a wrong type nested inside a set entry reports the full path.
#[test]
fn nested_wrong_type_reports_full_path() {
    let text = r#"{ "shot": "a", "duration_s": 1.0, "fps": 24,
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] },
        "set": [ { "id": "a", "primitive": "box" },
                 { "id": "b", "primitive": "box", "position_m": "here" } ] }"#;
    let (path, _message) = expect_field_error(parse_json(text));
    assert_eq!(path, "set[1].position_m");
}

// AC4: missing comma after line 3 -> error at line 4, column 3 (the `"` of `"fps"`,
// 1-based; counted by hand in fixtures/syntax_error.json).
#[test]
fn json_syntax_error_reports_line_and_column() {
    match parse_json(&fixture("syntax_error.json")) {
        Err(SchemaError::Syntax {
            format,
            line,
            column,
            message,
        }) => {
            assert_eq!(format, Format::Json);
            assert_eq!(line, 4, "line of the error: {message}");
            assert_eq!(column, 3, "column of the error: {message}");
            assert!(!message.is_empty());
        }
        other => panic!("expected SchemaError::Syntax, got {other:?}"),
    }
}

// AC4: a RON syntax error is a Syntax error in the RON format with a line on the broken
// line (line 2: the unterminated tuple).
#[test]
fn ron_syntax_error_reports_line() {
    let text = "(shot: \"a\", duration_s: 1.0, fps: 24,\n output: (width_px: 10 height_px: 10))";
    match parse_ron(text) {
        Err(SchemaError::Syntax { format, line, .. }) => {
            assert_eq!(format, Format::Ron);
            assert_eq!(line, 2);
        }
        other => panic!("expected SchemaError::Syntax, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC5: invalid asset references are rejected with a field path.

// AC5: each invalid reference in a cast entry fails with path `cast[0].asset`.
#[test]
fn invalid_cast_asset_reports_field_path() {
    for bad in [
        "chair",
        "catalog:chair",
        "http://example.com/chair.glb",
        "file:",
    ] {
        let text = format!(
            r#"{{ "shot": "a", "duration_s": 1.0, "fps": 24,
                 "camera": {{ "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] }},
                 "cast": [ {{ "id": "hero", "asset": "{bad}" }} ] }}"#
        );
        let (path, _message) = expect_field_error(parse_json(&text));
        assert_eq!(path, "cast[0].asset", "for asset `{bad}`");
    }
}

// AC5: an invalid reference in a set entry fails with path `set[1].asset`.
#[test]
fn invalid_set_asset_reports_field_path() {
    let text = r#"{ "shot": "a", "duration_s": 1.0, "fps": 24,
        "camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] },
        "set": [ { "id": "floor", "generator": "ground" },
                 { "id": "chair", "asset": "catalog:chair" } ] }"#;
    let (path, _message) = expect_field_error(parse_json(text));
    assert_eq!(path, "set[1].asset");
}

// ---------------------------------------------------------------------------------------
// AC6: parse_path dispatches on the extension and reports I/O errors.

// AC6: `.json` and `.ron` files parse with the matching parser.
#[test]
fn parse_path_dispatches_on_extension() {
    assert_eq!(
        parse_path(&fixture_path("full.json")).expect("full.json via parse_path"),
        expected_full()
    );
    assert_eq!(
        parse_path(&fixture_path("full.ron")).expect("full.ron via parse_path"),
        expected_full()
    );
}

// AC6: the extension match is case-insensitive.
#[test]
fn parse_path_extension_is_case_insensitive() {
    let dir = tempfile::tempdir().expect("temp dir");
    let json = dir.path().join("FULL.JSON");
    let ron = dir.path().join("Full.Ron");
    std::fs::copy(fixture_path("full.json"), &json).expect("copy json");
    std::fs::copy(fixture_path("full.ron"), &ron).expect("copy ron");
    assert_eq!(parse_path(&json).expect("FULL.JSON"), expected_full());
    assert_eq!(parse_path(&ron).expect("Full.Ron"), expected_full());
}

// AC6: other extensions (and no extension) fail with UnsupportedExtension carrying the path.
#[test]
fn parse_path_rejects_other_extensions() {
    let yaml = fixture_path("minimal.yaml");
    match parse_path(&yaml) {
        Err(SchemaError::UnsupportedExtension { path }) => assert_eq!(path, yaml),
        other => panic!("expected UnsupportedExtension, got {other:?}"),
    }

    let dir = tempfile::tempdir().expect("temp dir");
    let bare = dir.path().join("shot");
    std::fs::copy(fixture_path("minimal.json"), &bare).expect("copy");
    match parse_path(&bare) {
        Err(SchemaError::UnsupportedExtension { path }) => assert_eq!(path, bare),
        other => panic!("expected UnsupportedExtension, got {other:?}"),
    }
}

// AC6: a missing file fails with Io carrying the path.
#[test]
fn parse_path_reports_missing_file() {
    let missing = fixture_path("does_not_exist.json");
    match parse_path(&missing) {
        Err(SchemaError::Io { path, message }) => {
            assert_eq!(path, missing);
            assert!(!message.is_empty());
        }
        other => panic!("expected Io, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC7: serialise to JSON and parse again gives an equal value.

// AC7: round trip of the complete example.
#[test]
fn full_shot_round_trips_through_json() {
    let shot = parse_json(&fixture("full.json")).expect("full.json parses");
    let text = serde_json::to_string(&shot).expect("serialise shot");
    let again = parse_json(&text).expect("serialised shot parses");
    assert_eq!(again, shot);
    assert_eq!(again, expected_full());
}

// AC7: round trip of a shot that relied on defaults (from RON) through JSON.
#[test]
fn defaulted_shot_round_trips_through_json() {
    let shot = parse_ron(&fixture("full.ron")).expect("full.ron parses");
    let text = serde_json::to_string_pretty(&shot).expect("serialise shot");
    assert_eq!(parse_json(&text).expect("serialised shot parses"), shot);

    let minimal = parse_json(&fixture("minimal.json")).expect("minimal.json parses");
    let text = serde_json::to_string(&minimal).expect("serialise minimal");
    assert_eq!(
        parse_json(&text).expect("serialised minimal parses"),
        minimal
    );
}
