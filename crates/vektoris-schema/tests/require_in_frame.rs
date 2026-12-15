//! Integration tests for `Shot::require_in_frame` (issue #97, acceptance criteria 1-5).
//!
//! Expected codes, paths, messages and fixes are written by hand from the issue:
//! - `UNKNOWN_FRAME_SUBJECT` at `require_in_frame[i]` when the entry is not a set or cast
//!   ID; the message names the ID; fix "use the ID of an existing set or cast entry".
//! - `DUPLICATE_FRAME_SUBJECT` at `require_in_frame[i]` for every later occurrence of an
//!   ID already listed; fix "list each subject once".
//!
//! AC6 (existing schema tests keep passing) is covered by the existing test files; AC5's
//! freshness part by `json_schema.rs::committed_schema_file_is_up_to_date`.

use serde_json::Value;
use vektoris_schema::{
    LoadError, SchemaError, SchemaIssue, load_json, load_ron, parse_json, parse_ron,
    shot_json_schema,
};

const DOC: &str = "IDs of set or cast objects that must be fully visible in the camera view and \
                   not hidden behind other objects. Optional; default empty.";

/// A valid JSON shot with set entry `table` (box) and cast entry `hero`, plus `extra`
/// top-level fields (empty or starting with a comma).
fn json_shot(extra: &str) -> String {
    format!(
        r##"{{
  "shot": "frame_test",
  "duration_s": 2.0,
  "fps": 24,
  "set": [ {{ "id": "table", "primitive": "box", "size_m": [1.2, 0.75, 0.8], "color": "#8a6f4e" }} ],
  "cast": [ {{ "id": "hero", "asset": "catalog:characters/person_01", "position_m": [1.0, 0.0, 0.0] }} ],
  "camera": {{ "position_m": [0.0, 1.6, 4.0], "look_at": [0.0, 1.0, 0.0] }}{extra}
}}"##
    )
}

/// The same shot in RON.
fn ron_shot(extra: &str) -> String {
    format!(
        r##"#![enable(implicit_some)]
(
    shot: "frame_test",
    duration_s: 2.0,
    fps: 24,
    set: [ (id: "table", primitive: box, size_m: (1.2, 0.75, 0.8), color: "#8a6f4e") ],
    cast: [ (id: "hero", asset: "catalog:characters/person_01", position_m: (1.0, 0.0, 0.0)) ],
    camera: (position_m: (0.0, 1.6, 4.0), look_at: (0.0, 1.0, 0.0)),
    {extra}
)"##
    )
}

fn json_with_list(list: &str) -> String {
    json_shot(&format!(r#", "require_in_frame": {list}"#))
}

/// Issues from loading `text` that concern `require_in_frame`. Panics if the shot
/// fails to parse.
fn frame_issues(result: Result<vektoris_schema::ValidShot, LoadError>) -> Vec<SchemaIssue> {
    match result {
        Ok(_) => Vec::new(),
        Err(LoadError::Invalid(issues)) => issues
            .into_iter()
            .filter(|i| i.path.starts_with("require_in_frame"))
            .collect(),
        Err(LoadError::Schema(e)) => panic!("test shot does not parse: {e}"),
    }
}

/// Asserts the load fails with exactly one issue overall, and returns it.
fn single_issue(result: Result<vektoris_schema::ValidShot, LoadError>) -> SchemaIssue {
    match result {
        Ok(shot) => panic!(
            "expected exactly one issue, but the shot is valid: {:?}",
            shot.shot().require_in_frame
        ),
        Err(LoadError::Invalid(issues)) => {
            assert_eq!(issues.len(), 1, "expected exactly one issue: {issues:#?}");
            issues.into_iter().next().expect("length checked above")
        }
        Err(LoadError::Schema(e)) => panic!("test shot does not parse: {e}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC1: omitted means empty; a given list keeps its order (JSON and RON).

// AC1: JSON shot without the field parses with an empty list and stays valid.
#[test]
fn omitted_is_empty_json() {
    let shot = parse_json(&json_shot("")).expect("shot parses");
    assert_eq!(shot.require_in_frame, Vec::<String>::new());
    assert!(load_json(&json_shot("")).is_ok(), "shot must stay valid");
}

// AC1: RON shot without the field parses with an empty list.
#[test]
fn omitted_is_empty_ron() {
    let shot = parse_ron(&ron_shot("")).expect("shot parses");
    assert_eq!(shot.require_in_frame, Vec::<String>::new());
}

// AC1: `["table", "hero"]` keeps the given order (JSON).
#[test]
fn list_keeps_order_json() {
    let shot = parse_json(&json_with_list(r#"["table", "hero"]"#)).expect("shot parses");
    assert_eq!(shot.require_in_frame, vec!["table", "hero"]);
}

// AC1: `["table", "hero"]` keeps the given order (RON, no `Some(...)` needed).
#[test]
fn list_keeps_order_ron() {
    let shot =
        parse_ron(&ron_shot(r#"require_in_frame: ["table", "hero"],"#)).expect("shot parses");
    assert_eq!(shot.require_in_frame, vec!["table", "hero"]);
}

// ---------------------------------------------------------------------------------------
// AC2: a string instead of an array is a parse error at `require_in_frame`.

// AC2: `"require_in_frame": "hero"` -> SchemaError::Field { path: "require_in_frame" }.
#[test]
fn string_instead_of_array_is_a_field_error() {
    match parse_json(&json_with_list(r#""hero""#)) {
        Err(SchemaError::Field { path, .. }) => assert_eq!(path, "require_in_frame"),
        other => panic!("expected a field error at require_in_frame, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// AC3: an unknown subject.

// AC3: `["hero", "ghost"]` -> exactly one UNKNOWN_FRAME_SUBJECT at require_in_frame[1].
#[test]
fn unknown_subject_is_reported_at_its_index() {
    let issue = single_issue(load_json(&json_with_list(r#"["hero", "ghost"]"#)));
    assert_eq!(issue.code, "UNKNOWN_FRAME_SUBJECT");
    assert_eq!(issue.path, "require_in_frame[1]");
    assert!(
        issue.message.contains("ghost"),
        "message must name the ID: {}",
        issue.message
    );
    assert_eq!(issue.fix, "use the ID of an existing set or cast entry");
}

// AC3: the same rule applies to RON shots.
#[test]
fn unknown_subject_is_reported_ron() {
    let issue = single_issue(load_ron(&ron_shot(
        r#"require_in_frame: ["hero", "ghost"],"#,
    )));
    assert_eq!(issue.code, "UNKNOWN_FRAME_SUBJECT");
    assert_eq!(issue.path, "require_in_frame[1]");
}

// AC3: unknown subjects are reported at their own index (first entry here), and an ID
// that is only a look_at point or the shot ID does not count as a subject.
#[test]
fn unknown_subject_at_first_index() {
    let issue = single_issue(load_json(&json_with_list(r#"["frame_test", "table"]"#)));
    assert_eq!(issue.code, "UNKNOWN_FRAME_SUBJECT");
    assert_eq!(issue.path, "require_in_frame[0]");
    assert!(issue.message.contains("frame_test"), "{}", issue.message);
}

// ---------------------------------------------------------------------------------------
// AC4: duplicates; set and cast IDs are both accepted.

// AC4: `["table", "table"]` -> DUPLICATE_FRAME_SUBJECT at require_in_frame[1] only.
#[test]
fn duplicate_set_subject_reports_later_occurrence_only() {
    let issue = single_issue(load_json(&json_with_list(r#"["table", "table"]"#)));
    assert_eq!(issue.code, "DUPLICATE_FRAME_SUBJECT");
    assert_eq!(issue.path, "require_in_frame[1]");
    assert_eq!(issue.fix, "list each subject once");
}

// AC4: a cast ID duplicated later in a list with a set ID -> one issue at the later index;
// the set ID `table` and the cast ID `hero` are otherwise accepted.
#[test]
fn duplicate_cast_subject_with_set_subject() {
    let issues = frame_issues(load_json(&json_with_list(r#"["hero", "table", "hero"]"#)));
    let found: Vec<(&str, &str)> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(
        found,
        vec![("DUPLICATE_FRAME_SUBJECT", "require_in_frame[2]")]
    );
}

// AC4: every later occurrence is reported (three copies -> indices 1 and 2).
#[test]
fn every_later_duplicate_is_reported() {
    let issues = frame_issues(load_json(&json_with_list(r#"["table", "table", "table"]"#)));
    let found: Vec<(&str, &str)> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(
        found,
        vec![
            ("DUPLICATE_FRAME_SUBJECT", "require_in_frame[1]"),
            ("DUPLICATE_FRAME_SUBJECT", "require_in_frame[2]"),
        ]
    );
}

// ---------------------------------------------------------------------------------------
// AC5: the exported schema describes the field.

// AC5: `require_in_frame` is an optional array of strings described by the doc comment.
#[test]
fn schema_has_require_in_frame_array_of_strings() {
    let schema = shot_json_schema();
    let property = &schema["properties"]["require_in_frame"];
    assert_eq!(property["type"], Value::from("array"), "{property}");
    assert_eq!(
        property["items"]["type"],
        Value::from("string"),
        "{property}"
    );
    let description = property["description"]
        .as_str()
        .unwrap_or_else(|| panic!("require_in_frame has no description: {property}"));
    let normalise = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(normalise(description), normalise(DOC));
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    assert!(
        !required.contains(&Value::from("require_in_frame")),
        "require_in_frame must be optional: {required:?}"
    );
}
