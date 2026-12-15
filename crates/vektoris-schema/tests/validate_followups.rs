//! Integration tests for issue #105: `NON_POSITIVE_DURATION` whatever the fps, opening
//! fields checked for NaN/infinity even when the room size is missing or invalid, and the
//! documented `OPENING_OUTSIDE_WALL` rule for `width_m`/`height_m` <= 0.
//!
//! Expected `(code, path)` lists are written by hand from the issue's acceptance criteria
//! (report order: sorted by path as strings, then code). Non-finite values cannot be written
//! in JSON, so the shots are parsed from valid JSON and the field is set on the parsed
//! `Shot` before `validate` is called.

use std::path::Path;

use vektoris_schema::{SchemaIssue, Shot, parse_json, validate};

/// The minimal camera of `tests/validate.rs`.
const CAMERA: &str = r#""camera": { "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] }"#;

/// A shot with the given header values and the minimal camera.
fn header(fps: u32, duration_s: &str) -> String {
    format!(r#"{{ "shot": "s", "duration_s": {duration_s}, "fps": {fps}, {CAMERA} }}"#)
}

/// A valid header (24 fps, 2 s) with the minimal camera and one set entry `entry`.
fn with_set(entry: &str) -> String {
    format!(r#"{{ "shot": "s", "duration_s": 2.0, "fps": 24, {CAMERA}, "set": [ {entry} ] }}"#)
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

fn assert_issues(label: &str, shot: &Shot, expected: &[(&'static str, &str)]) {
    let issues = issues_of(label, shot);
    let expected: Vec<(&'static str, String)> = expected
        .iter()
        .map(|(c, p)| (*c, (*p).to_owned()))
        .collect();
    assert_eq!(
        codes_and_paths(&issues),
        expected,
        "case {label:?}: full issue list {issues:#?}"
    );
}

fn first_opening(shot: &mut Shot) -> &mut vektoris_schema::Opening {
    shot.set[0]
        .openings
        .first_mut()
        .expect("test shot has one opening")
}

// AC1: an unsupported fps with a zero or negative duration reports both
// NON_POSITIVE_DURATION and UNSUPPORTED_FPS ("duration_s" < "fps" as strings).
#[test]
fn non_positive_duration_is_reported_with_unsupported_fps() {
    for duration in ["0.0", "-1.0"] {
        let label = format!("fps 23, duration_s {duration}");
        let shot = parse(&label, &header(23, duration));
        assert_issues(
            &label,
            &shot,
            &[
                ("NON_POSITIVE_DURATION", "duration_s"),
                ("UNSUPPORTED_FPS", "fps"),
            ],
        );
    }
}

// AC1 (scope: "including -0.0"): negative zero is not positive either.
#[test]
fn negative_zero_duration_is_reported_with_unsupported_fps() {
    let mut shot = parse("fps 23, duration -0.0", &header(23, "1.0"));
    shot.duration_s = -0.0;
    assert_issues(
        "fps 23, duration -0.0",
        &shot,
        &[
            ("NON_POSITIVE_DURATION", "duration_s"),
            ("UNSUPPORTED_FPS", "fps"),
        ],
    );
}

// AC2: a positive duration with an unsupported fps gets no frame-count check
// (0.5 s at 23 fps would be 11.5 frames, i.e. fractional).
#[test]
fn positive_duration_with_unsupported_fps_only_reports_fps() {
    let shot = parse("fps 23, duration 0.5", &header(23, "0.5"));
    assert_issues("fps 23, duration 0.5", &shot, &[("UNSUPPORTED_FPS", "fps")]);
}

// AC2: with a supported fps, a zero duration is reported exactly once.
#[test]
fn zero_duration_with_supported_fps_is_reported_once() {
    let shot = parse("fps 24, duration 0.0", &header(24, "0.0"));
    assert_issues(
        "fps 24, duration 0.0",
        &shot,
        &[("NON_POSITIVE_DURATION", "duration_s")],
    );
    let mut shot = parse("fps 24, duration -0.0", &header(24, "1.0"));
    shot.duration_s = -0.0;
    assert_issues(
        "fps 24, duration -0.0",
        &shot,
        &[("NON_POSITIVE_DURATION", "duration_s")],
    );
}

// AC3: an invalid room size does not hide a NaN opening width, and no
// OPENING_OUTSIDE_WALL is reported without a valid size.
#[test]
fn nan_opening_width_is_reported_with_invalid_size() {
    let label = "room size [0, 3, 4], door width NaN";
    let mut shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room", "size_m": [0.0, 3.0, 4.0],
                 "openings": [ { "wall": "north", "kind": "door", "width_m": 1.0, "height_m": 2.0 } ] }"#,
        ),
    );
    first_opening(&mut shot).width_m = f32::NAN;
    assert_issues(
        label,
        &shot,
        &[
            ("NON_FINITE_NUMBER", "set[0].openings[0].width_m"),
            ("INVALID_SIZE", "set[0].size_m"),
        ],
    );
}

// AC4: a missing room size does not hide an infinite opening offset.
#[test]
fn infinite_opening_offset_is_reported_with_missing_size() {
    let label = "room without size, window offset +inf";
    let mut shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room",
                 "openings": [ { "wall": "east", "kind": "window", "width_m": 1.0, "height_m": 1.0 } ] }"#,
        ),
    );
    first_opening(&mut shot).offset_m = f32::INFINITY;
    assert_issues(
        label,
        &shot,
        &[
            ("NON_FINITE_NUMBER", "set[0].openings[0].offset_m"),
            ("MISSING_SIZE", "set[0].size_m"),
        ],
    );
}

// AC4: a non-finite room size does not hide a NaN opening height; both are
// NON_FINITE_NUMBER and nothing else is reported.
#[test]
fn nan_opening_height_is_reported_with_non_finite_size() {
    let label = "room size [NaN, 3, 4], door height NaN";
    let mut shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room", "size_m": [5.0, 3.0, 4.0],
                 "openings": [ { "wall": "south", "kind": "door", "width_m": 1.0, "height_m": 2.0 } ] }"#,
        ),
    );
    shot.set[0].size_m = Some([f32::NAN, 3.0, 4.0]);
    first_opening(&mut shot).height_m = f32::NAN;
    assert_issues(
        label,
        &shot,
        &[
            ("NON_FINITE_NUMBER", "set[0].openings[0].height_m"),
            ("NON_FINITE_NUMBER", "set[0].size_m"),
        ],
    );
}

// AC4 (scope: "sill_m (when given)"): an explicit non-finite sill is reported even
// when the size is missing.
#[test]
fn infinite_sill_is_reported_with_missing_size() {
    let label = "room without size, window sill -inf";
    let mut shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room",
                 "openings": [ { "wall": "west", "kind": "window", "width_m": 1.0, "height_m": 1.0, "sill_m": 0.9 } ] }"#,
        ),
    );
    first_opening(&mut shot).sill_m = Some(f32::NEG_INFINITY);
    assert_issues(
        label,
        &shot,
        &[
            ("NON_FINITE_NUMBER", "set[0].openings[0].sill_m"),
            ("MISSING_SIZE", "set[0].size_m"),
        ],
    );
}

// AC4 (scope: "Entries with a source count != 1 keep skipping all opening checks"):
// a room that also has a primitive reports only SET_SOURCE_COUNT.
#[test]
fn source_count_error_still_skips_opening_checks() {
    let label = "room + box without size, door width NaN";
    let mut shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room", "primitive": "box",
                 "openings": [ { "wall": "north", "kind": "door", "width_m": 1.0, "height_m": 2.0 } ] }"#,
        ),
    );
    first_opening(&mut shot).width_m = f32::NAN;
    assert_issues(label, &shot, &[("SET_SOURCE_COUNT", "set[0]")]);
}

// AC5: unchanged behaviour — a zero-width opening in a valid room does not fit.
#[test]
fn zero_width_opening_is_outside_wall() {
    let label = "valid room, door width 0";
    let shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room", "size_m": [5.0, 2.6, 4.0],
                 "openings": [ { "wall": "north", "kind": "door", "width_m": 0.0, "height_m": 2.0 } ] }"#,
        ),
    );
    assert_issues(
        label,
        &shot,
        &[("OPENING_OUTSIDE_WALL", "set[0].openings[0]")],
    );
}

// AC5: unchanged behaviour — openings on a box give only UNEXPECTED_FIELD_FOR_SOURCE,
// even when an opening field is non-finite.
#[test]
fn openings_on_a_box_are_only_unexpected() {
    let label = "box with openings";
    let json = with_set(
        r#"{ "id": "crate", "primitive": "box", "size_m": [1.0, 1.0, 1.0],
             "openings": [ { "wall": "north", "kind": "door", "width_m": 0.5, "height_m": 0.5 } ] }"#,
    );
    let shot = parse(label, &json);
    assert_issues(
        label,
        &shot,
        &[("UNEXPECTED_FIELD_FOR_SOURCE", "set[0].openings")],
    );
    let mut shot = parse(label, &json);
    first_opening(&mut shot).width_m = f32::NAN;
    assert_issues(
        label,
        &shot,
        &[("UNEXPECTED_FIELD_FOR_SOURCE", "set[0].openings")],
    );
}

// Scope ("OPENING_OUTSIDE_WALL fix text in code"): the fix names positive width and height.
#[test]
fn opening_outside_wall_fix_text_mentions_positive_size() {
    let label = "valid room, door height 0";
    let shot = parse(
        label,
        &with_set(
            r#"{ "id": "room", "generator": "room", "size_m": [5.0, 2.6, 4.0],
                 "openings": [ { "wall": "north", "kind": "door", "width_m": 1.0, "height_m": 0.0 } ] }"#,
        ),
    );
    let issues = issues_of(label, &shot);
    assert_eq!(issues.len(), 1, "{issues:#?}");
    assert_eq!(
        issues[0].fix,
        "use width_m and height_m > 0, reduce them, move offset_m toward the wall centre or lower sill_m so the opening lies within the wall"
    );
}

fn agent_guide() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent-guide.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

// AC6: the guide's §8.1 OPENING_OUTSIDE_WALL row documents width/height <= 0.
#[test]
fn guide_row_documents_non_positive_width_and_height() {
    let guide = agent_guide();
    let rows: Vec<&str> = guide
        .lines()
        .filter(|l| l.starts_with("| `OPENING_OUTSIDE_WALL` |"))
        .collect();
    assert_eq!(
        rows.len(),
        1,
        "expected one OPENING_OUTSIDE_WALL row: {rows:#?}"
    );
    assert!(
        rows[0].contains("`width_m` or `height_m` is <= 0"),
        "row does not mention width/height <= 0: {}",
        rows[0]
    );
}

// Docs impact: the paragraph above the §8.1 table states the new reporting rules.
#[test]
fn guide_paragraph_states_duration_and_opening_rules() {
    let guide = agent_guide();
    let start = guide.find("### 8.1 Schema errors").expect("§8.1 heading");
    let table = start + guide[start..].find("| Code |").expect("§8.1 table header");
    let paragraph = guide[start..table]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for phrase in [
        "`NON_POSITIVE_DURATION` is reported whatever the fps",
        "`FRACTIONAL_FRAME_COUNT` and `DURATION_TOO_LONG` need a supported fps",
        "checked for NaN and infinity even when its `size_m` is missing or invalid",
    ] {
        assert!(
            paragraph.contains(phrase),
            "§8.1 paragraph lacks {phrase:?}: {paragraph}"
        );
    }
}
