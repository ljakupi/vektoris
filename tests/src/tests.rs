use super::*;

#[test]
fn extracts_only_tagged_vektoris_blocks() {
    let md = "intro\n```json shot\n{\"a\": 1}\n```\n```rust\nfn x() {}\n```\n```ron sequence\n(a: 1)\n```\n```json\n{}\n```\n";
    let found = extract_examples(md);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].format, "json");
    assert_eq!(found[0].kind, "shot");
    assert_eq!(found[0].line, 2);
    assert_eq!(found[0].text, "{\"a\": 1}");
    assert_eq!(found[1].format, "ron");
    assert_eq!(found[1].kind, "sequence");
}

#[test]
fn ignored_block_contents_are_not_misread_as_fences() {
    let md = "```text\n```json shot\n```\n";
    // The second line closes the `text` block; nothing is extracted.
    assert!(extract_examples(md).is_empty());
}

#[test]
fn syntax_errors_are_reported() {
    let bad = DocExample {
        format: "json".into(),
        kind: "shot".into(),
        line: 1,
        text: "{ not json".into(),
    };
    assert!(validate_example(&bad).is_err());
}

fn example(format: &str, kind: &str, text: &str) -> DocExample {
    DocExample {
        format: format.into(),
        kind: kind.into(),
        line: 1,
        text: text.into(),
    }
}

// AC5 (#13): a valid shot example passes (JSON and RON).
#[test]
fn valid_shot_examples_pass() {
    let json = r#"{
        "shot": "doc_example",
        "duration_s": 2.0,
        "fps": 24,
        "set": [ { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] } ],
        "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": "crate" }
    }"#;
    assert_eq!(validate_example(&example("json", "shot", json)), Ok(()));
    let ron = r#"(
        shot: "doc_example",
        duration_s: 2.0,
        fps: 24,
        camera: (position_m: (0.0, 1.5, 4.0), look_at: (0.0, 1.0, 0.0)),
    )"#;
    assert_eq!(validate_example(&example("ron", "shot", ron)), Ok(()));
}

// AC5 (#13): a shot example with an unknown field fails (it is syntactically valid
// JSON, so only schema parsing can catch it).
#[test]
fn shot_example_with_unknown_field_fails() {
    let json = r#"{
        "shot": "doc_example",
        "duration_s": 2.0,
        "fps": 24,
        "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 1.0, 0.0] },
        "colour_grade": "warm"
    }"#;
    let err = validate_example(&example("json", "shot", json)).expect_err("unknown field");
    assert!(err.contains("colour_grade"), "{err}");
}

// AC5 (#13): a shot example with a duplicate ID fails semantic validation and the
// message names the code.
#[test]
fn shot_example_with_duplicate_id_fails() {
    let json = r#"{
        "shot": "doc_example",
        "duration_s": 2.0,
        "fps": 24,
        "set": [
            { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] },
            { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] }
        ],
        "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 1.0, 0.0] }
    }"#;
    let err = validate_example(&example("json", "shot", json)).expect_err("duplicate id");
    assert!(err.contains("DUPLICATE_ID"), "{err}");
    let ron = r#"(
        shot: "doc_example",
        duration_s: 2.0,
        fps: 24,
        cast: [
            (id: "alex", asset: "catalog:characters/person_01"),
            (id: "alex", asset: "catalog:characters/person_02"),
        ],
        camera: (position_m: (0.0, 1.5, 4.0), look_at: "alex"),
    )"#;
    let err = validate_example(&example("ron", "shot", ron)).expect_err("duplicate id");
    assert!(err.contains("DUPLICATE_ID"), "{err}");
}

// AC5 (#13): sequence examples stay syntax-only until Phase 6.
#[test]
fn sequence_examples_are_checked_for_syntax_only() {
    assert_eq!(
        validate_example(&example("json", "sequence", r#"{ "anything": [1, 2] }"#)),
        Ok(())
    );
    assert!(validate_example(&example("json", "sequence", "{ broken")).is_err());
}
