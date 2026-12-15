//! Unit tests of the pure `validate` helpers (issue #33, AC5–AC6).
//!
//! Reports are built by hand through the facade re-exports (#98), so the expectations
//! do not depend on which validators are registered. Expected values come from the
//! issue: exit 1 iff the report has an `error` diagnostic; the envelope is
//! `{"ok": !has_errors, "errors": [], "report": <Report JSON>}` and a diagnostic has the
//! seven keys of `Diagnostic` (#25).

use serde_json::{Value, json};
use vektoris::{Diagnostic, Report, Severity, TimeRange};

use super::{report_exit_code, report_json};

fn diagnostic(code: &'static str, severity: Severity) -> Diagnostic {
    Diagnostic::new(
        code,
        severity,
        vec!["sofa".to_owned(), "table".to_owned()],
        TimeRange {
            from_s: 0.5,
            to_s: 2.0,
        },
        "sofa and table overlap by 0.200 m",
        "move sofa 0.2 m along +X",
    )
    .with_detail("depth_m", 0.25)
}

// AC5: one `error` diagnostic → exit code 1.
#[test]
fn report_exit_code_is_1_with_an_error() {
    let report = Report::new(vec![diagnostic("TEST_ERROR", Severity::Error)]);
    assert_eq!(report_exit_code(&report), 1);
}

// AC5: an error among warnings and infos still → 1.
#[test]
fn report_exit_code_is_1_with_an_error_among_others() {
    let report = Report::new(vec![
        diagnostic("TEST_WARNING", Severity::Warning),
        diagnostic("TEST_ERROR", Severity::Error),
        diagnostic("TEST_INFO", Severity::Info),
    ]);
    assert_eq!(report_exit_code(&report), 1);
}

// AC5: only warnings and infos → exit code 0 (they do not fail).
#[test]
fn report_exit_code_is_0_with_warnings_and_infos_only() {
    let report = Report::new(vec![
        diagnostic("TEST_WARNING", Severity::Warning),
        diagnostic("TEST_INFO", Severity::Info),
    ]);
    assert_eq!(report_exit_code(&report), 0);
}

// AC5: no diagnostics → exit code 0.
#[test]
fn report_exit_code_is_0_for_an_empty_report() {
    assert_eq!(report_exit_code(&Report::default()), 0);
}

// AC6: one warning → `ok: true`, `errors: []`, the warning with all seven keys under
// `report.diagnostics[0]`, and the counts of the Report JSON.
#[test]
fn report_json_with_one_warning() {
    let report = Report::new(vec![diagnostic("TEST_WARNING", Severity::Warning)]);
    let value = report_json(&report);

    let object = value.as_object().expect("envelope is a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["errors", "ok", "report"]);
    assert_eq!(value["ok"], Value::Bool(true));
    assert_eq!(value["errors"], json!([]));

    let diagnostics = value["report"]["diagnostics"]
        .as_array()
        .expect("report.diagnostics is an array");
    assert_eq!(diagnostics.len(), 1);
    let expected = json!({
        "code": "TEST_WARNING",
        "severity": "warning",
        "objects": ["sofa", "table"],
        "time_range": { "from_s": 0.5, "to_s": 2.0 },
        "message": "sofa and table overlap by 0.200 m",
        "fix": "move sofa 0.2 m along +X",
        "details": { "depth_m": 0.25 },
    });
    assert_eq!(diagnostics[0], expected);
    assert_eq!(
        diagnostics[0].as_object().map(serde_json::Map::len),
        Some(7)
    );

    assert_eq!(value["report"]["errors"], json!(0));
    assert_eq!(value["report"]["warnings"], json!(1));
    assert_eq!(value["report"]["infos"], json!(0));
}

// AC6: one error → `ok: false` (validators ran, so `errors` stays `[]` and `report` is
// present).
#[test]
fn report_json_with_one_error() {
    let report = Report::new(vec![diagnostic("TEST_ERROR", Severity::Error)]);
    let value = report_json(&report);
    assert_eq!(value["ok"], Value::Bool(false));
    assert_eq!(value["errors"], json!([]));
    assert_eq!(value["report"]["diagnostics"][0]["code"], "TEST_ERROR");
    assert_eq!(value["report"]["diagnostics"][0]["severity"], "error");
    assert_eq!(value["report"]["errors"], json!(1));
}

// AC6 (and AC1's JSON shape): an empty report → `ok: true`, empty diagnostics.
#[test]
fn report_json_for_an_empty_report() {
    let value = report_json(&Report::default());
    assert_eq!(
        value,
        json!({
            "ok": true,
            "errors": [],
            "report": { "diagnostics": [], "errors": 0, "warnings": 0, "infos": 0 },
        })
    );
}
