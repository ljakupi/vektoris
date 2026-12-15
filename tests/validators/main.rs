//! Validator case harness (issue #98): every directory in `validators/cases/<case>/` is a
//! shot plus the diagnostics `vektoris::validate_shot` must report for it.
//!
//! Case layout:
//! - `shot.json` (or `shot.ron`): the shot;
//! - `expected.json`: `{"diagnostics": [{"code": "GROUND_FLOATING", "severity":
//!   "warning", "objects": ["crate"]}, ...]}`, in report order;
//! - `catalog/` (optional): a catalog directory passed as `ValidateOptions::catalog`;
//!   without it the bundled catalog is used.
//!
//! The harness compares `(code, severity, objects)` of every diagnostic of the report with
//! the expected list exactly, in order, and checks that every diagnostic has a non-empty
//! `message` and `fix` and covers the whole shot, `time_range == [0, duration_s)`.
//!
//! Validator issues (#26–#31) add their known-bad cases here. The clean cases of #98
//! (`clean_room`, `clean_ground`) must stay free of diagnostics.

use std::path::{Path, PathBuf};

use vektoris::{
    Diagnostic, Report, Severity, TimeRange, ValidateOptions, load_shot, validate_shot,
};
use vektoris_testkit::paths::fixture;

/// Cases that issue #98 adds; validator issues add more directories.
const REQUIRED_CASES: [&str; 2] = ["clean_ground", "clean_room"];

/// One expected diagnostic: `(code, severity, objects)`.
#[derive(Debug, Clone, PartialEq)]
struct Expected {
    code: String,
    severity: String,
    objects: Vec<String>,
}

/// A loaded case directory.
#[derive(Debug)]
struct Case {
    /// The case directory name.
    name: String,
    /// `shot.json` or `shot.ron`.
    shot: PathBuf,
    /// The expected diagnostics, in report order.
    expected: Vec<Expected>,
    /// The case's own `catalog/` directory, if any.
    catalog: Option<PathBuf>,
}

/// Every case directory below `validators/cases/`, sorted by name.
fn case_dirs() -> Vec<PathBuf> {
    let root = fixture("validators/cases");
    let entries = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read case directory {}: {e}", root.display()));
    let mut dirs: Vec<PathBuf> = entries
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The shot file of a case: `shot.json`, else `shot.ron`.
fn shot_file(dir: &Path) -> Option<PathBuf> {
    ["shot.json", "shot.ron"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

/// Lowercase name of a severity, as in the report JSON.
fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

/// Parses one entry of `expected.json`'s `diagnostics` list.
fn parse_expected(value: &serde_json::Value) -> Option<Expected> {
    let code = value.get("code")?.as_str()?.to_owned();
    let severity = value.get("severity")?.as_str()?.to_owned();
    if !["error", "warning", "info"].contains(&severity.as_str()) {
        return None;
    }
    let objects = value
        .get("objects")?
        .as_array()?
        .iter()
        .map(|o| o.as_str().map(str::to_owned))
        .collect::<Option<Vec<String>>>()?;
    Some(Expected {
        code,
        severity,
        objects,
    })
}

/// Loads a case directory; `Err` holds a message that names the directory.
fn load_case(dir: &Path) -> Result<Case, String> {
    let name = dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let label = dir.display();
    let expected_path = dir.join("expected.json");
    if !expected_path.is_file() {
        return Err(format!("case {label}: missing expected.json"));
    }
    let Some(shot) = shot_file(dir) else {
        return Err(format!("case {label}: missing shot.json or shot.ron"));
    };
    let text = std::fs::read_to_string(&expected_path)
        .map_err(|e| format!("case {label}: cannot read expected.json: {e}"))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("case {label}: invalid expected.json: {e}"))?;
    let Some(list) = value
        .get("diagnostics")
        .and_then(serde_json::Value::as_array)
    else {
        return Err(format!(
            "case {label}: expected.json needs a \"diagnostics\" array"
        ));
    };
    let mut expected = Vec::with_capacity(list.len());
    for (i, entry) in list.iter().enumerate() {
        let Some(e) = parse_expected(entry) else {
            return Err(format!(
                "case {label}: diagnostics[{i}] needs a string \"code\", a \"severity\" of \
                 error/warning/info and a string array \"objects\": {entry}"
            ));
        };
        expected.push(e);
    }
    let catalog_dir = dir.join("catalog");
    let catalog = catalog_dir.is_dir().then_some(catalog_dir);
    Ok(Case {
        name,
        shot,
        expected,
        catalog,
    })
}

/// Compares a report with a case's expectations; `Err` names the case and shows both
/// lists on a mismatch.
fn check_report(
    name: &str,
    expected: &[Expected],
    report: &Report,
    duration_s: f64,
) -> Result<(), String> {
    let actual: Vec<Expected> = report
        .diagnostics()
        .iter()
        .map(|d: &Diagnostic| Expected {
            code: d.code.to_owned(),
            severity: severity_name(d.severity).to_owned(),
            objects: d.objects.clone(),
        })
        .collect();
    if actual != expected {
        return Err(format!(
            "case {name}: diagnostics differ\n    expected: {expected:?}\n    actual:   {actual:?}"
        ));
    }
    let whole_shot = TimeRange {
        from_s: 0.0,
        to_s: duration_s,
    };
    for d in report.diagnostics() {
        if d.message.trim().is_empty() || d.fix.trim().is_empty() {
            return Err(format!(
                "case {name}: {} {:?} needs a non-empty message and fix",
                d.code, d.objects
            ));
        }
        if d.time_range != whole_shot {
            return Err(format!(
                "case {name}: {} {:?} covers {:?}, expected the whole shot {whole_shot:?}",
                d.code, d.objects, d.time_range
            ));
        }
    }
    Ok(())
}

/// Runs one loaded case.
fn run_case(case: &Case) -> Result<(), String> {
    let name = &case.name;
    let options = ValidateOptions {
        catalog: case.catalog.clone(),
    };
    let report = validate_shot(&case.shot, &options).map_err(|e| {
        let codes: Vec<String> = e.report().into_iter().map(|r| r.code).collect();
        format!("case {name}: validate_shot failed with {codes:?}: {e}")
    })?;
    let shot =
        load_shot(&case.shot).map_err(|e| format!("case {name}: shot does not load: {e}"))?;
    check_report(name, &case.expected, &report, shot.shot().duration_s)
}

/// A fresh, empty directory below Cargo's per-test temp dir.
fn scratch_case(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("validators_harness")
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear scratch case");
    }
    std::fs::create_dir_all(&dir).expect("create scratch case");
    dir
}

// AC1/AC4: every directory in `tests/validators/cases/` is discovered (including the two
// clean cases of #98), loads and produces exactly its expected diagnostics.
#[test]
fn every_case_passes() {
    let dirs = case_dirs();
    let names: Vec<String> = dirs
        .iter()
        .filter_map(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    for required in REQUIRED_CASES {
        assert!(
            names.iter().any(|n| n == required),
            "case {required} not found in {names:?}"
        );
    }
    let failures: Vec<String> = dirs
        .iter()
        .filter_map(|d| load_case(d).and_then(|case| run_case(&case)).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} validator case(s) failed:\n  {}",
        failures.len(),
        dirs.len(),
        failures.join("\n  ")
    );
}

// AC1: `validate_shot` on the clean cases returns `Ok(report)` with no diagnostics (and
// therefore zero counts), using the bundled catalog.
#[test]
fn clean_cases_have_no_diagnostics() {
    for case in REQUIRED_CASES {
        let path = fixture(format!("validators/cases/{case}/shot.json"));
        let report = match validate_shot(&path, &ValidateOptions::default()) {
            Ok(report) => report,
            Err(e) => panic!("{case}: expected Ok(report), got {e}"),
        };
        assert!(
            report.diagnostics().is_empty(),
            "{case}: expected no diagnostics, got {:?}",
            report.diagnostics()
        );
        let counts = report.counts();
        assert_eq!(
            (counts.errors, counts.warnings, counts.infos),
            (0, 0, 0),
            "{case}"
        );
    }
}

// AC4: a case directory without `expected.json` makes the loader return an error naming
// that directory.
#[test]
fn loader_rejects_case_without_expected_json() {
    let dir = scratch_case("case_without_expected_q7");
    std::fs::copy(
        fixture("validators/cases/clean_ground/shot.json"),
        dir.join("shot.json"),
    )
    .expect("copy shot");
    let err = load_case(&dir).expect_err("a case without expected.json must fail");
    assert!(
        err.contains("case_without_expected_q7") && err.contains("expected.json"),
        "message must name the directory and the missing file: {err}"
    );
}

// AC4: a case directory without a shot file makes the loader return an error naming that
// directory.
#[test]
fn loader_rejects_case_without_shot_file() {
    let dir = scratch_case("case_without_shot_q7");
    std::fs::write(dir.join("expected.json"), "{ \"diagnostics\": [] }\n").expect("write");
    let err = load_case(&dir).expect_err("a case without a shot file must fail");
    assert!(
        err.contains("case_without_shot_q7") && err.contains("shot"),
        "message must name the directory and the missing shot file: {err}"
    );
}

// AC4: the loader reads `expected.json` in order and passes an optional `catalog/`
// directory on; a case without one uses the bundled catalog (`None`).
#[test]
fn loader_reads_expected_list_and_catalog_dir() {
    let dir = scratch_case("case_with_catalog_q7");
    std::fs::write(dir.join("shot.ron"), "()\n").expect("write shot");
    std::fs::write(
        dir.join("expected.json"),
        r#"{ "diagnostics": [
            { "code": "B_CODE", "severity": "error", "objects": ["b", "a"] },
            { "code": "A_CODE", "severity": "info", "objects": [] }
        ] }"#,
    )
    .expect("write expected");
    std::fs::create_dir_all(dir.join("catalog")).expect("create catalog");
    let case = load_case(&dir).expect("case loads");
    assert_eq!(case.shot, dir.join("shot.ron"));
    assert_eq!(case.catalog, Some(dir.join("catalog")));
    assert_eq!(
        case.expected,
        vec![
            Expected {
                code: "B_CODE".to_owned(),
                severity: "error".to_owned(),
                objects: vec!["b".to_owned(), "a".to_owned()],
            },
            Expected {
                code: "A_CODE".to_owned(),
                severity: "info".to_owned(),
                objects: vec![],
            },
        ]
    );
    let clean = load_case(&fixture("validators/cases/clean_room")).expect("clean_room loads");
    assert_eq!(clean.catalog, None);
    assert!(clean.expected.is_empty());
}

// AC4: on a mismatch the harness fails with the case name and both lists; a diagnostic
// with an empty fix or a partial time range fails too.
#[test]
fn check_report_names_case_and_both_lists() {
    let whole = TimeRange {
        from_s: 0.0,
        to_s: 2.0,
    };
    let diagnostic = Diagnostic::new(
        "GROUND_FLOATING",
        Severity::Warning,
        vec!["crate".to_owned()],
        whole,
        "crate floats 0.3 m above the ground",
        "lower crate by 0.3 m",
    );
    let report = Report::new(vec![diagnostic.clone()]);
    let expected = vec![Expected {
        code: "GROUND_FLOATING".to_owned(),
        severity: "warning".to_owned(),
        objects: vec!["crate".to_owned()],
    }];
    assert_eq!(check_report("demo_case", &expected, &report, 2.0), Ok(()));

    let err = check_report("demo_case", &[], &report, 2.0).expect_err("mismatch must fail");
    assert!(
        err.contains("demo_case") && err.contains("GROUND_FLOATING") && err.contains("[]"),
        "message must name the case and show both lists: {err}"
    );

    let wrong_severity = vec![Expected {
        severity: "error".to_owned(),
        ..expected[0].clone()
    }];
    assert!(check_report("demo_case", &wrong_severity, &report, 2.0).is_err());

    let mut no_fix = diagnostic.clone();
    no_fix.fix = String::new();
    let err = check_report("demo_case", &expected, &Report::new(vec![no_fix]), 2.0)
        .expect_err("empty fix must fail");
    assert!(err.contains("demo_case"), "{err}");

    let mut partial = diagnostic;
    partial.time_range = TimeRange {
        from_s: 0.5,
        to_s: 2.0,
    };
    assert!(check_report("demo_case", &expected, &Report::new(vec![partial]), 2.0).is_err());
}

// AC5: validating the same case twice gives byte-identical JSON reports.
#[test]
fn validation_is_deterministic() {
    for case in REQUIRED_CASES {
        let path = fixture(format!("validators/cases/{case}/shot.json"));
        let options = ValidateOptions::default();
        let first = validate_shot(&path, &options).unwrap_or_else(|e| panic!("{case}: {e}"));
        let second = validate_shot(&path, &options).unwrap_or_else(|e| panic!("{case}: {e}"));
        let a = serde_json::to_string(&first).expect("report serialises");
        let b = serde_json::to_string(&second).expect("report serialises");
        assert_eq!(a, b, "{case}: reports differ");
    }
}
