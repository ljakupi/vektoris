//! Unit tests of the shared CLI output helpers (issue #35, AC5; issue #127, AC1, AC2, AC4).
//!
//! Expected values come from the issue: `Render` → exit 2, every other error → exit 1;
//! the `--json` envelope is `{"ok": false, "errors": [ErrorReport, …]}` with the
//! reports of `vektoris::Error::report()` (#23); text output is one line
//! `error {code}: {message}` per report.

use std::io::{self, Write};
use std::process::ExitCode;

use serde_json::Value;
use vektoris::{Error, MissingAsset, RenderError, SchemaIssue};

use super::{
    EXIT_ENVIRONMENT, EXIT_INPUT, EXIT_OK, anyhow_error_json, anyhow_error_text, error_json,
    error_text, exit_code_for, write_stdout,
};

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

/// A writer whose `write` always fails with `BrokenPipe`, like a closed stdout.
#[derive(Default)]
struct BrokenWriter {
    write_calls: usize,
}

impl Write for BrokenWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        self.write_calls += 1;
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A writer that accepts bytes but fails when they are flushed, like a buffered stdout.
#[derive(Default)]
struct BrokenOnFlush {
    written: Vec<u8>,
}

impl Write for BrokenOnFlush {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

/// Asserts that `err_out` is exactly one `OUTPUT_WRITE_FAILED` line about stdout.
fn assert_stdout_failure_line(err_out: &[u8]) {
    let text = std::str::from_utf8(err_out).expect("the error line is UTF-8");
    assert_eq!(text.lines().count(), 1, "one line expected: {text:?}");
    assert!(text.ends_with('\n'), "line is not terminated: {text:?}");
    assert!(
        text.starts_with("error OUTPUT_WRITE_FAILED: "),
        "wrong prefix: {text:?}"
    );
    assert!(
        text.contains("writing to stdout"),
        "missing context: {text:?}"
    );
}

// #127 AC1: the text reaches `out`, `err_out` stays empty, exit 0.
#[test]
fn write_stdout_writes_text_and_returns_0() {
    let mut out = Vec::new();
    let mut err_out = Vec::new();
    let code = write_stdout("abc\n", &mut out, &mut err_out);
    assert_eq!(out, b"abc\n");
    assert!(err_out.is_empty(), "unexpected error output: {err_out:?}");
    assert_eq!(code, ExitCode::from(0));
}

// #127 AC2: a broken `out` gives exit 2 and one line on `err_out`; after the failed
// write nothing more is written to `out`.
#[test]
fn write_stdout_reports_a_broken_pipe_on_err_out_only() {
    let mut out = BrokenWriter::default();
    let mut err_out = Vec::new();
    let code = write_stdout("abc\n", &mut out, &mut err_out);
    assert_eq!(code, ExitCode::from(2));
    assert_stdout_failure_line(&err_out);
    assert_eq!(out.write_calls, 1, "`out` was written to after the error");
}

// #127 AC2 (the helper flushes): a failure that only shows on flush is reported as well,
// and the error does not go to `out`.
#[test]
fn write_stdout_reports_a_flush_failure() {
    let mut out = BrokenOnFlush::default();
    let mut err_out = Vec::new();
    let code = write_stdout("abc\n", &mut out, &mut err_out);
    assert_eq!(code, ExitCode::from(2));
    assert_stdout_failure_line(&err_out);
    assert_eq!(
        out.written, b"abc\n",
        "only the text may be written to `out`"
    );
}

// #127 AC2: if `err_out` fails as well there is no panic and the exit code is still 2.
#[test]
fn write_stdout_survives_a_broken_err_out() {
    let mut out = BrokenWriter::default();
    let mut err_out = BrokenWriter::default();
    let code = write_stdout("abc\n", &mut out, &mut err_out);
    assert_eq!(code, ExitCode::from(2));
    assert!(err_out.write_calls > 0, "the error was never reported");
}

/// The CLI-level failure of #127 AC4: cause `boom`, context `writing x`.
fn cli_failure() -> anyhow::Error {
    anyhow::anyhow!("boom").context("writing x")
}

// #127 AC4: the envelope of a CLI-level failure, with the whole context chain.
#[test]
fn anyhow_error_json_is_the_output_write_failed_envelope() {
    assert_eq!(
        parse_envelope(&anyhow_error_json(&cli_failure())),
        serde_json::json!({
            "ok": false,
            "errors": [{
                "code": "OUTPUT_WRITE_FAILED",
                "message": "writing x: boom",
                "details": {},
            }],
        })
    );
}

// #127 AC4: the text form is exactly one terminated line.
#[test]
fn anyhow_error_text_is_one_line() {
    assert_eq!(
        anyhow_error_text(&cli_failure()),
        "error OUTPUT_WRITE_FAILED: writing x: boom\n"
    );
}
