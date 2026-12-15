//! Integration tests for the static camera, lighting and background fields
//! (issue #12, acceptance criteria 1-6; AC6 is also covered by the updated fixtures in
//! `parse_shot.rs`).
//!
//! Expected values are written by hand from the fixture files and the issue: camera
//! defaults are those of `vektoris_camera::Lens::default()` (35 mm, `[36, 24]`,
//! near 0.05 m, far 500 m); a directional light without `color` is white (`"#ffffff"`).

use std::path::{Path, PathBuf};

use vektoris_schema::{
    AmbientSpec, CameraSpec, LightSpec, LightingSpec, LookAt, SchemaError, Shot, parse_json,
    parse_path, parse_ron,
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

fn expect_field_error(result: Result<Shot, SchemaError>) -> (String, String) {
    match result {
        Err(SchemaError::Field { path, message }) => (path, message),
        other => panic!("expected SchemaError::Field, got {other:?}"),
    }
}

/// A JSON shot header followed by `extra` (a camera, lighting, ...) as top-level fields.
fn json_shot(extra: &str) -> String {
    format!(r#"{{ "shot": "a", "duration_s": 1.0, "fps": 24, {extra} }}"#)
}

/// A JSON shot whose camera has the given `look_at` value (JSON text).
fn json_shot_with_look_at(look_at: &str) -> String {
    json_shot(&format!(
        r#""camera": {{ "position_m": [0.0, 1.6, 4.0], "look_at": {look_at} }}"#
    ))
}

/// A JSON shot with a valid camera and the given `lighting` value (JSON text).
fn json_shot_with_lighting(lighting: &str) -> String {
    json_shot(&format!(
        r#""camera": {{ "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] }},
           "lighting": {lighting}"#
    ))
}

/// The shot described by `fixtures/camera_lighting.json` and `.ron`, written by hand.
fn expected_camera_lighting() -> Shot {
    Shot {
        format_version: 1,
        shot: "lit_counter".to_owned(),
        duration_s: 3.0,
        fps: 25,
        output: vektoris_schema::Output {
            width_px: 1280,
            height_px: 720,
        },
        set: Vec::new(),
        cast: Vec::new(),
        camera: CameraSpec {
            position_m: [2.5, 1.7, 4.0],
            look_at: LookAt::Point([0.0, 0.9, -1.5]),
            focal_length_mm: 50.0,
            sensor_mm: [23.6, 15.6],
            near_m: 0.1,
            far_m: 120.0,
            aperture_f: Some(2.8),
            focus_distance_m: Some(4.75),
        },
        require_in_frame: Vec::new(),
        lighting: Some(LightingSpec {
            ambient: Some(AmbientSpec {
                color: "#404850".to_owned(),
                intensity: 0.5,
            }),
            lights: vec![
                LightSpec::Directional {
                    direction: [-0.4, -1.0, -0.3],
                    color: "#fff1dc".to_owned(),
                    intensity: 0.9,
                },
                LightSpec::Directional {
                    direction: [1.0, -0.5, 0.0],
                    color: "#ffffff".to_owned(),
                    intensity: 0.25,
                },
            ],
        }),
        background: Some("#202830".to_owned()),
    }
}

// ---------------------------------------------------------------------------------------
// AC1: a shot without `camera` fails with a field error naming `camera`.

// AC1: JSON shot without camera -> Field error whose message names `camera`.
#[test]
fn missing_camera_is_a_field_error_json() {
    let (_path, message) = expect_field_error(parse_json(&json_shot(r#""set": []"#)));
    assert!(
        message.contains("camera"),
        "message must name the missing field `camera`: {message}"
    );
}

// AC1: RON shot without camera -> Field error whose message names `camera`.
#[test]
fn missing_camera_is_a_field_error_ron() {
    let text = r#"(shot: "a", duration_s: 1.0, fps: 24)"#;
    let (_path, message) = expect_field_error(parse_ron(text));
    assert!(
        message.contains("camera"),
        "message must name the missing field `camera`: {message}"
    );
}

// ---------------------------------------------------------------------------------------
// AC2: `look_at` is a point or an object ID; anything else fails at `camera.look_at`.

// AC2: `[0, 1, 0]` (JSON integers) parses as a point.
#[test]
fn look_at_array_is_a_point() {
    let shot = parse_json(&json_shot_with_look_at("[0, 1, 0]")).expect("point look_at parses");
    assert_eq!(shot.camera.look_at, LookAt::Point([0.0, 1.0, 0.0]));
}

// AC2: `"hero"` parses as an object ID.
#[test]
fn look_at_string_is_an_object() {
    let shot = parse_json(&json_shot_with_look_at(r#""hero""#)).expect("object look_at parses");
    assert_eq!(shot.camera.look_at, LookAt::Object("hero".to_owned()));
}

// AC2: the same two forms in RON (a tuple point and a string).
#[test]
fn look_at_forms_in_ron() {
    let point = parse_ron(
        r#"(shot: "a", duration_s: 1.0, fps: 24,
            camera: (position_m: (0.0, 1.6, 4.0), look_at: (0.0, 1.0, 0.0)))"#,
    )
    .expect("RON point look_at parses");
    assert_eq!(point.camera.look_at, LookAt::Point([0.0, 1.0, 0.0]));

    let object = parse_ron(
        r#"(shot: "a", duration_s: 1.0, fps: 24,
            camera: (position_m: (0.0, 1.6, 4.0), look_at: "hero"))"#,
    )
    .expect("RON object look_at parses");
    assert_eq!(object.camera.look_at, LookAt::Object("hero".to_owned()));
}

// AC2: any other JSON type (number, bool, null, object, wrong-length array) fails with
// path `camera.look_at`.
#[test]
fn look_at_other_types_fail_at_camera_look_at() {
    for bad in ["5", "true", "null", r#"{ "x": 0.0 }"#, "[0.0, 1.0]"] {
        let (path, _message) = expect_field_error(parse_json(&json_shot_with_look_at(bad)));
        assert_eq!(path, "camera.look_at", "for look_at `{bad}`");
    }
}

// ---------------------------------------------------------------------------------------
// AC3: camera defaults (the values of `vektoris_camera::Lens::default()`).

// AC3: only position_m and look_at given -> 35 mm, [36, 24], 0.05 m, 500 m, no
// aperture or focus distance.
#[test]
fn camera_defaults_json() {
    let shot = parse_json(&json_shot_with_look_at(r#""hero""#)).expect("camera parses");
    assert_eq!(
        shot.camera,
        CameraSpec {
            position_m: [0.0, 1.6, 4.0],
            look_at: LookAt::Object("hero".to_owned()),
            focal_length_mm: 35.0,
            sensor_mm: [36.0, 24.0],
            near_m: 0.05,
            far_m: 500.0,
            aperture_f: None,
            focus_distance_m: None,
        }
    );
}

// AC3: the same defaults apply in RON.
#[test]
fn camera_defaults_ron() {
    let shot = parse_ron(
        r#"(shot: "a", duration_s: 1.0, fps: 24,
            camera: (position_m: (1.0, 2.0, 3.0), look_at: (0.0, 0.0, 0.0)))"#,
    )
    .expect("RON camera parses");
    assert_eq!(
        shot.camera,
        CameraSpec {
            position_m: [1.0, 2.0, 3.0],
            look_at: LookAt::Point([0.0, 0.0, 0.0]),
            focal_length_mm: 35.0,
            sensor_mm: [36.0, 24.0],
            near_m: 0.05,
            far_m: 500.0,
            aperture_f: None,
            focus_distance_m: None,
        }
    );
}

// AC3: each default applies independently when only some lens fields are given.
#[test]
fn camera_defaults_fill_only_omitted_fields() {
    let shot = parse_json(&json_shot(
        r#""camera": { "position_m": [0.0, 1.6, 4.0], "look_at": "hero",
                       "focal_length_mm": 85.0, "far_m": 50.0 }"#,
    ))
    .expect("camera parses");
    assert_eq!(shot.camera.focal_length_mm, 85.0);
    assert_eq!(shot.camera.sensor_mm, [36.0, 24.0]);
    assert_eq!(shot.camera.near_m, 0.05);
    assert_eq!(shot.camera.far_m, 50.0);
}

// AC3: lighting and background are optional; omitted they stay unset (the default rig
// and `#9aa4ad` are applied in #22).
#[test]
fn lighting_and_background_are_optional() {
    let shot = parse_json(&json_shot_with_look_at(r#""hero""#)).expect("shot parses");
    assert_eq!(shot.lighting, None);
    assert_eq!(shot.background, None);
}

// AC3: a misspelled camera field is rejected (deny_unknown_fields) at path `camera`.
#[test]
fn misspelled_camera_field_fails() {
    let (path, message) = expect_field_error(parse_json(&json_shot(
        r#""camera": { "position_m": [0.0, 1.6, 4.0], "look_at": "hero", "focal_mm": 50.0 }"#,
    )));
    assert_eq!(path, "camera");
    assert!(
        message.contains("focal_mm"),
        "message must name the unknown field: {message}"
    );
}

// ---------------------------------------------------------------------------------------
// AC4: directional lights; unknown types and misspelled fields fail.

// AC4: a directional light parses; `color` defaults to white.
#[test]
fn directional_light_parses() {
    let shot = parse_json(&json_shot_with_lighting(
        r##"{ "lights": [
              { "type": "directional", "direction": [0.0, -2.0, 0.0], "color": "#ffeedd", "intensity": 1.5 },
              { "type": "directional", "direction": [1.0, -1.0, 0.0], "intensity": 0.3 }
           ] }"##,
    ))
    .expect("directional lights parse");
    assert_eq!(
        shot.lighting,
        Some(LightingSpec {
            ambient: None,
            lights: vec![
                LightSpec::Directional {
                    direction: [0.0, -2.0, 0.0],
                    color: "#ffeedd".to_owned(),
                    intensity: 1.5,
                },
                LightSpec::Directional {
                    direction: [1.0, -1.0, 0.0],
                    color: "#ffffff".to_owned(),
                    intensity: 0.3,
                },
            ],
        })
    );
}

// AC4: ambient alone parses; `lights` defaults to empty.
#[test]
fn ambient_only_lighting_parses() {
    let shot = parse_json(&json_shot_with_lighting(
        r##"{ "ambient": { "color": "#808080", "intensity": 0.4 } }"##,
    ))
    .expect("ambient-only lighting parses");
    assert_eq!(
        shot.lighting,
        Some(LightingSpec {
            ambient: Some(AmbientSpec {
                color: "#808080".to_owned(),
                intensity: 0.4,
            }),
            lights: Vec::new(),
        })
    );
}

// AC4: `"type": "spot"` fails with path `lighting.lights[0]` and a message that lists the
// supported type `directional`.
#[test]
fn unknown_light_type_fails_with_path_and_supported_types() {
    let (path, message) = expect_field_error(parse_json(&json_shot_with_lighting(
        r#"{ "lights": [ { "type": "spot", "direction": [0.0, -1.0, 0.0], "intensity": 1.0 } ] }"#,
    )));
    assert_eq!(path, "lighting.lights[0]");
    assert!(
        message.contains("directional"),
        "message must list the supported light types: {message}"
    );
}

// AC4: an unknown light type in the second entry reports index 1.
#[test]
fn unknown_light_type_reports_its_index() {
    let (path, _message) = expect_field_error(parse_json(&json_shot_with_lighting(
        r#"{ "lights": [
              { "type": "directional", "direction": [0.0, -1.0, 0.0], "intensity": 1.0 },
              { "type": "point", "direction": [0.0, -1.0, 0.0], "intensity": 1.0 }
           ] }"#,
    )));
    assert_eq!(path, "lighting.lights[1]");
}

// AC4: a misspelled field of a directional light (`intensty`) fails, names the field and
// reports the light's path (unknown fields report the enclosing entry, as in #11).
#[test]
fn misspelled_light_field_fails() {
    let (path, message) = expect_field_error(parse_json(&json_shot_with_lighting(
        r#"{ "lights": [ { "type": "directional", "direction": [0.0, -1.0, 0.0], "intensty": 1.0 } ] }"#,
    )));
    assert_eq!(path, "lighting.lights[0]");
    assert!(
        message.contains("intensty"),
        "message must name the unknown field: {message}"
    );
}

// AC4: the same misspelling fails in RON.
#[test]
fn misspelled_light_field_fails_ron() {
    let text = r#"#![enable(implicit_some)]
        (shot: "a", duration_s: 1.0, fps: 24,
         camera: (position_m: (0.0, 1.6, 4.0), look_at: "hero"),
         lighting: (lights: [(type: "directional", direction: (0.0, -1.0, 0.0), intensty: 1.0)]))"#;
    let (_path, message) = expect_field_error(parse_ron(text));
    assert!(
        message.contains("intensty"),
        "message must name the unknown field: {message}"
    );
}

// AC4: a misspelled lighting or ambient field fails too.
#[test]
fn misspelled_lighting_fields_fail() {
    let (path, message) =
        expect_field_error(parse_json(&json_shot_with_lighting(r#"{ "light": [] }"#)));
    assert_eq!(path, "lighting");
    assert!(message.contains("light"), "{message}");

    let (path, message) = expect_field_error(parse_json(&json_shot_with_lighting(
        r##"{ "ambient": { "colour": "#808080", "intensity": 0.4 } }"##,
    )));
    assert_eq!(path, "lighting.ambient");
    assert!(message.contains("colour"), "{message}");
}

// ---------------------------------------------------------------------------------------
// AC5: JSON and RON versions of the same camera/lighting block parse to equal values.

// AC5: the JSON fixture parses to the hand-written expected shot.
#[test]
fn camera_lighting_json_parses_to_expected() {
    let shot = parse_json(&fixture("camera_lighting.json")).expect("camera_lighting.json");
    assert_eq!(shot, expected_camera_lighting());
}

// AC5: the RON fixture parses to the same shot.
#[test]
fn camera_lighting_ron_parses_to_expected() {
    let shot = parse_ron(&fixture("camera_lighting.ron")).expect("camera_lighting.ron");
    assert_eq!(shot, expected_camera_lighting());
}

// AC5: JSON and RON agree, also via parse_path.
#[test]
fn camera_lighting_json_and_ron_are_equal() {
    let json = parse_path(&fixture_path("camera_lighting.json")).expect("json via parse_path");
    let ron = parse_path(&fixture_path("camera_lighting.ron")).expect("ron via parse_path");
    assert_eq!(json, ron);
}

// AC5: the camera/lighting block survives a JSON serialise/parse round trip.
#[test]
fn camera_lighting_round_trips_through_json() {
    let shot = parse_ron(&fixture("camera_lighting.ron")).expect("camera_lighting.ron");
    let text = serde_json::to_string(&shot).expect("serialise shot");
    assert_eq!(parse_json(&text).expect("serialised shot parses"), shot);
}

// ---------------------------------------------------------------------------------------
// AC6: the #11 example fixtures contain a camera and still parse.

// AC6: full.json, full.ron and minimal.json parse and carry their cameras.
#[test]
fn updated_example_fixtures_parse_with_camera() {
    for name in ["full.json", "full.ron"] {
        let shot = parse_path(&fixture_path(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(shot.camera.position_m, [3.0, 1.6, 3.5], "{name}");
        assert_eq!(
            shot.camera.look_at,
            LookAt::Object("counter".to_owned()),
            "{name}"
        );
        assert_eq!(shot.camera.focal_length_mm, 28.0, "{name}");
    }
    let minimal = parse_json(&fixture("minimal.json")).expect("minimal.json parses");
    assert_eq!(minimal.camera.look_at, LookAt::Point([0.0, 1.0, 0.0]));
}
