//! `vektoris validate` end to end (issue #33, AC1–AC4, AC7).
//!
//! Runs the real binary on the `clean_ground` case of #98 and on shots written to a
//! temporary directory (primitives and generators only, so the bundled catalog works).
//! Expected values come from the issue: exit 0 / 1, the text summary line of
//! `Report::to_text` (#25), the `--json` envelope `{"ok", "errors"[, "report"]}` and the
//! stable error codes of #13/#23.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use vektoris_testkit::paths::workspace_root;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vektoris"))
        .args(args)
        .output()
        .expect("the vektoris binary starts")
}

fn run_validate(shot: &Path, json: bool) -> Output {
    let shot = shot.to_str().expect("UTF-8 test path");
    if json {
        run(&["validate", shot, "--json"])
    } else {
        run(&["validate", shot])
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Parses stdout as exactly one JSON document.
fn json_stdout(output: &Output) -> Value {
    let out = stdout(output);
    serde_json::from_str(&out).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON document ({e}): {out:?}; stderr: {}",
            stderr(output)
        )
    })
}

fn assert_exit(output: &Output, code: i32, what: &str) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{what}: exit status; stdout: {}; stderr: {}",
        stdout(output),
        stderr(output)
    );
}

/// The `code`s of the envelope's `errors` array.
fn error_codes(envelope: &Value) -> Vec<String> {
    envelope["errors"]
        .as_array()
        .expect("`errors` is an array")
        .iter()
        .map(|e| {
            e["code"]
                .as_str()
                .expect("error code is a string")
                .to_owned()
        })
        .collect()
}

/// Asserts the envelope of a shot that could not be validated: `ok: false`, a non-empty
/// `errors` array and no `report` key.
fn assert_failure_envelope(envelope: &Value) {
    let object = envelope.as_object().expect("envelope is a JSON object");
    assert_eq!(envelope["ok"], Value::Bool(false), "envelope: {envelope}");
    assert!(
        !object.contains_key("report"),
        "validators did not run, so there is no `report` key: {envelope}"
    );
    assert!(
        envelope["errors"].as_array().is_some_and(|e| !e.is_empty()),
        "`errors` is a non-empty array: {envelope}"
    );
}

/// Writes `text` as `shot.json` in a fresh temporary directory.
fn write_shot(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shot.json");
    std::fs::write(&path, text).expect("write shot");
    (dir, path)
}

fn clean_ground() -> PathBuf {
    workspace_root().join("tests/validators/cases/clean_ground/shot.json")
}

// AC1: the clean shot exits 0 and prints only the summary line.
#[test]
fn clean_shot_text() {
    let output = run_validate(&clean_ground(), false);
    assert_exit(&output, 0, "validate clean_ground");
    assert_eq!(stdout(&output), "0 errors, 0 warnings, 0 infos\n");
}

// AC1: with `--json` the clean shot gives `ok: true`, `errors: []`,
// `report.diagnostics: []`, and exits 0.
#[test]
fn clean_shot_json() {
    let output = run_validate(&clean_ground(), true);
    assert_exit(&output, 0, "validate clean_ground --json");
    let envelope = json_stdout(&output);
    assert_eq!(envelope["ok"], Value::Bool(true), "envelope: {envelope}");
    assert_eq!(envelope["errors"], serde_json::json!([]));
    assert_eq!(envelope["report"]["diagnostics"], serde_json::json!([]));
    assert_eq!(envelope["report"]["errors"], serde_json::json!(0));
}

const SCHEMA_ERROR_SHOT: &str = r#"{
  "shot": "Kitchen",
  "duration_s": 2.0,
  "fps": 23,
  "output": { "width_px": 320, "height_px": 240 },
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [20.0, 0.0, 20.0] },
    { "id": "box", "primitive": "box", "size_m": [1.0, 1.0, 1.0], "position_m": [0.0, 0.0, 0.0] }
  ],
  "camera": { "position_m": [3.0, 1.5, 4.0], "look_at": "box" }
}"#;

// AC2: a schema error (non-snake_case shot name, fps 23) exits 1; text mode puts
// `INVALID_ID` and `UNSUPPORTED_FPS` on stderr.
#[test]
fn schema_error_text() {
    let (_dir, shot) = write_shot(SCHEMA_ERROR_SHOT);
    let output = run_validate(&shot, false);
    assert_exit(&output, 1, "validate schema-error shot");
    let err = stderr(&output);
    for code in ["INVALID_ID", "UNSUPPORTED_FPS"] {
        assert!(
            err.lines().any(|line| line.contains(code)),
            "stderr has a line with {code}: {err:?}"
        );
    }
}

// AC2: with `--json`: exit 1, `ok: false`, both codes in `errors[*].code`, no `report`.
#[test]
fn schema_error_json() {
    let (_dir, shot) = write_shot(SCHEMA_ERROR_SHOT);
    let output = run_validate(&shot, true);
    assert_exit(&output, 1, "validate schema-error shot --json");
    let envelope = json_stdout(&output);
    assert_failure_envelope(&envelope);
    let codes = error_codes(&envelope);
    for code in ["INVALID_ID", "UNSUPPORTED_FPS"] {
        assert!(
            codes.iter().any(|c| c == code),
            "errors include {code}: {codes:?}"
        );
    }
}

const MISSING_ASSET_SHOT: &str = r#"{
  "shot": "missing_asset",
  "duration_s": 2.0,
  "fps": 24,
  "output": { "width_px": 320, "height_px": 240 },
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [20.0, 0.0, 20.0] },
    { "id": "ghost", "asset": "catalog:furniture/does_not_exist", "position_m": [0.0, 0.0, 0.0] }
  ],
  "camera": { "position_m": [3.0, 1.5, 4.0], "look_at": [0.0, 0.5, 0.0] }
}"#;

// AC3: a missing catalog asset exits 1 and the JSON has an `ASSET_MISSING` error.
#[test]
fn missing_asset_json() {
    let (_dir, shot) = write_shot(MISSING_ASSET_SHOT);
    let output = run_validate(&shot, true);
    assert_exit(&output, 1, "validate missing-asset shot --json");
    let envelope = json_stdout(&output);
    assert_failure_envelope(&envelope);
    let codes = error_codes(&envelope);
    assert!(
        codes.iter().any(|c| c == "ASSET_MISSING"),
        "errors include ASSET_MISSING: {codes:?}"
    );
}

// AC3: text mode also exits 1 and names the code on stderr.
#[test]
fn missing_asset_text() {
    let (_dir, shot) = write_shot(MISSING_ASSET_SHOT);
    let output = run_validate(&shot, false);
    assert_exit(&output, 1, "validate missing-asset shot");
    assert!(
        stderr(&output).contains("ASSET_MISSING"),
        "stderr: {}",
        stderr(&output)
    );
}

// AC4: a shot path that does not exist exits 1 with an error report whose message names
// the path (`--json`).
#[test]
fn missing_file_json() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("no_such_shot.json");
    let output = run_validate(&path, true);
    assert_exit(&output, 1, "validate missing file --json");
    let envelope = json_stdout(&output);
    assert_failure_envelope(&envelope);
    let path_text = path.display().to_string();
    let errors = envelope["errors"].as_array().expect("`errors` is an array");
    assert!(
        errors.iter().any(|e| e["message"]
            .as_str()
            .is_some_and(|m| m.contains(&path_text))),
        "an error message names {path_text}: {envelope}"
    );
}

// AC4: text mode: exit 1, stderr names the path.
#[test]
fn missing_file_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("no_such_shot.json");
    let output = run_validate(&path, false);
    assert_exit(&output, 1, "validate missing file");
    let path_text = path.display().to_string();
    assert!(
        stderr(&output).contains(&path_text),
        "stderr names {path_text}: {}",
        stderr(&output)
    );
}

// AC7: `vektoris validate --help` exits 0 and lists `--json` and `--catalog`.
#[test]
fn validate_help_lists_options() {
    let output = run(&["validate", "--help"]);
    assert_exit(&output, 0, "validate --help");
    let out = stdout(&output);
    assert!(out.contains("--json"), "help lists --json: {out}");
    assert!(out.contains("--catalog"), "help lists --catalog: {out}");
}
