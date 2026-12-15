//! Unit tests of the shared CLI output helpers (issue #35, AC5).
//!
//! Expected values come from the issue: `Render` → exit 2, every other error → exit 1;
//! the `--json` envelope is `{"ok": false, "errors": [ErrorReport, …]}` with the
//! reports of `vektoris::Error::report()` (#23); text output is one line
//! `error {code}: {message}` per report.

use std::process::ExitCode;

use serde_json::Value;
use vektoris::{Error, MissingAsset, RenderError, SchemaIssue};

use super::{EXIT_ENVIRONMENT, EXIT_INPUT, EXIT_OK, error_json, error_text, exit_code_for};

fn render_error() -> Error {
    Error::Render(RenderError::NoAdapter("no adapter found".to_owned()))
}

fn invalid_error() -> Error {
    Error::Invalid(vec![
        SchemaIssue {
            path: "set[0].id".to_owned(),
            code: "INVALID_ID",
            message: "id \"Bad Id\" is not snake_case".to_owned(),
            fix: "use lowercase letters, digits and underscores".to_owned(),
        },
        SchemaIssue {
            path: "duration_s".to_owned(),
            code: "NON_POSITIVE_DURATION",
            message: "duration_s must be > 0".to_owned(),
            fix: "set duration_s to a positive number of seconds".to_owned(),
        },
    ])
}

fn assets_missing_error() -> Error {
    Error::AssetsMissing(vec![MissingAsset {
        object_id: "sofa".to_owned(),
        reference: "catalog:furniture/sofa_missing".to_owned(),
        candidates: vec![],
    }])
}

// AC5: `exit_code_for` returns 2 (`EXIT_ENVIRONMENT`) for `Error::Render(..)`.
#[test]
fn exit_code_for_render_is_2() {
    assert_eq!(EXIT_ENVIRONMENT, 2);
    assert_eq!(exit_code_for(&render_error()), ExitCode::from(2));
    let size = Error::Render(RenderError::InvalidSize {
        width_px: 0,
        height_px: 480,
        max_px: 8192,
    });
    assert_eq!(exit_code_for(&size), ExitCode::from(2));
}

// AC5: `exit_code_for` returns 1 (`EXIT_INPUT`) for `Error::Invalid(..)` and
// `Error::AssetsMissing(..)`; `EXIT_OK` is 0.
#[test]
fn exit_code_for_input_errors_is_1() {
    assert_eq!((EXIT_OK, EXIT_INPUT), (0, 1));
    assert_eq!(exit_code_for(&invalid_error()), ExitCode::from(1));
    assert_eq!(exit_code_for(&assets_missing_error()), ExitCode::from(1));
    let time = Error::InvalidTime {
        time_s: 9.0,
        duration_s: 4.0,
    };
    assert_eq!(exit_code_for(&time), ExitCode::from(1));
}

/// Parses `text` as exactly one JSON document.
fn parse_envelope(text: &str) -> Value {
    serde_json::from_str(text).expect("error_json returns one JSON document")
}

/// Checks the envelope shape and that `errors` is `err.report()`, in order.
fn assert_envelope(err: &Error) {
    let envelope = parse_envelope(&error_json(err));
    let object = envelope.as_object().expect("envelope is a JSON object");
    let keys: Vec<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(keys.len(), 2, "envelope keys: {keys:?}");
    assert_eq!(envelope["ok"], Value::Bool(false));
    let errors = envelope["errors"].as_array().expect("`errors` is an array");
    assert!(!errors.is_empty(), "`errors` must not be empty");
    let first = errors[0].as_object().expect("error entry is an object");
    for key in ["code", "message", "details"] {
        assert!(
            first.contains_key(key),
            "first error lacks `{key}`: {first:?}"
        );
    }
    assert!(first["code"].is_string());
    assert!(first["message"].is_string());
    assert!(first["details"].is_object());
    let expected = serde_json::to_value(err.report()).expect("ErrorReport serialises");
    assert_eq!(envelope["errors"], expected);
}

// AC5: `--json` envelope has `ok: false` and an `errors` array whose first element has
// `code`, `message` and `details` (single report).
#[test]
fn error_json_envelope_for_render_error() {
    let err = render_error();
    assert_envelope(&err);
    let envelope = parse_envelope(&error_json(&err));
    assert_eq!(envelope["errors"].as_array().map(Vec::len), Some(1));
    assert_eq!(envelope["errors"][0]["code"], "GPU_UNAVAILABLE");
}

// AC5: one envelope lists every report of the error (one per schema issue), in order.
#[test]
fn error_json_envelope_lists_every_report() {
    let err = invalid_error();
    assert_envelope(&err);
    let envelope = parse_envelope(&error_json(&err));
    let codes: Vec<&str> = envelope["errors"]
        .as_array()
        .expect("`errors` is an array")
        .iter()
        .filter_map(|e| e["code"].as_str())
        .collect();
    assert_eq!(codes, ["INVALID_ID", "NON_POSITIVE_DURATION"]);
}

// AC5: missing assets use the `ASSET_MISSING` report inside the envelope.
#[test]
fn error_json_envelope_for_missing_assets() {
    let err = assets_missing_error();
    assert_envelope(&err);
    let envelope = parse_envelope(&error_json(&err));
    assert_eq!(envelope["errors"][0]["code"], "ASSET_MISSING");
}

// AC5 (text form of `report_error`): one line `error {code}: {message}` per report.
#[test]
fn error_text_is_one_line_per_report() {
    let err = invalid_error();
    let expected: Vec<String> = err
        .report()
        .iter()
        .map(|r| format!("error {}: {}", r.code, r.message))
        .collect();
    assert_eq!(expected.len(), 2);
    let text = error_text(&err);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines, expected);
    assert!(lines[0].starts_with("error INVALID_ID: "));
}
