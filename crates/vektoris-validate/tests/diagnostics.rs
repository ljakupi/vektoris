//! #25 AC1–AC3: severity order, diagnostic JSON, report sorting, counts and output.
//!
//! Expected values are written by hand from the issue (text format, JSON shape, sort
//! key `(from_s, severity, code, objects, message)`).

use std::collections::BTreeMap;

use serde_json::json;
use vektoris_validate::{Counts, Diagnostic, Report, Severity, TimeRange};

/// Builds a diagnostic with a struct literal, so the sorting and output tests do not
/// depend on `Diagnostic::new`.
fn diag(
    from_s: f64,
    severity: Severity,
    code: &'static str,
    objects: &[&str],
    message: &str,
) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        objects: objects.iter().map(|s| (*s).to_owned()).collect(),
        time_range: TimeRange {
            from_s,
            to_s: from_s + 1.0,
        },
        message: message.to_owned(),
        fix: "change the shot.".to_owned(),
        details: BTreeMap::new(),
    }
}

// AC1: Error < Warning < Info; a diagnostic with one detail serialises to exactly the
// keys code, severity (lowercase), objects, time_range {from_s, to_s}, message, fix,
// details.
#[test]
fn severity_orders_errors_first_and_diagnostic_serialises_to_the_documented_keys() {
    assert!(Severity::Error < Severity::Warning);
    assert!(Severity::Warning < Severity::Info);

    let d = Diagnostic::new(
        "CAMERA_INSIDE_OBJECT",
        Severity::Error,
        vec!["camera".to_owned(), "sofa".to_owned()],
        TimeRange {
            from_s: 0.5,
            to_s: 2.0,
        },
        "camera is 0.25 m inside sofa.",
        "move the camera back by 0.35 m.",
    )
    .with_detail("depth_m", 0.25);

    assert_eq!(d.code, "CAMERA_INSIDE_OBJECT");
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.objects, vec!["camera".to_owned(), "sofa".to_owned()]);
    assert_eq!(d.details.get("depth_m"), Some(&0.25));
    assert_eq!(d.details.len(), 1);

    let value = serde_json::to_value(&d).expect("diagnostic serialises");
    assert_eq!(
        value,
        json!({
            "code": "CAMERA_INSIDE_OBJECT",
            "severity": "error",
            "objects": ["camera", "sofa"],
            "time_range": { "from_s": 0.5, "to_s": 2.0 },
            "message": "camera is 0.25 m inside sofa.",
            "fix": "move the camera back by 0.35 m.",
            "details": { "depth_m": 0.25 }
        })
    );
}

// AC1: every severity serialises as its lowercase name.
#[test]
fn severities_serialise_lowercase() {
    let names: Vec<serde_json::Value> = [Severity::Error, Severity::Warning, Severity::Info]
        .iter()
        .map(|s| {
            let d = Diagnostic::new(
                "X",
                *s,
                Vec::new(),
                TimeRange {
                    from_s: 0.0,
                    to_s: 1.0,
                },
                "m",
                "f",
            );
            serde_json::to_value(&d).expect("serialises")["severity"].clone()
        })
        .collect();
    assert_eq!(names, vec![json!("error"), json!("warning"), json!("info")]);
}

/// The six AC2 diagnostics in their hand-sorted order. Each neighbouring pair differs
/// first in exactly the key that decides its order:
/// 0/1 objects (`["a"]` < `["a", "b"]`), 1/2 objects (`["a", "b"]` < `["b"]`),
/// 2/3 message, 3/4 severity (Error before Warning even though `A_CODE` < `B_CODE`),
/// 4/5 time (from 0.0 before 1.0 even though the later one is an error with `A_CODE`).
fn sorted_six() -> Vec<Diagnostic> {
    vec![
        diag(0.0, Severity::Error, "B_CODE", &["a"], "m"),
        diag(0.0, Severity::Error, "B_CODE", &["a", "b"], "m"),
        diag(0.0, Severity::Error, "B_CODE", &["b"], "m"),
        diag(0.0, Severity::Error, "B_CODE", &["b"], "n"),
        diag(0.0, Severity::Warning, "A_CODE", &["a"], "m"),
        diag(1.0, Severity::Error, "A_CODE", &[], "m"),
    ]
}

// AC2: shuffled input is sorted by from_s, severity, code, objects, message.
#[test]
fn report_sorts_by_time_severity_code_objects_message() {
    let s = sorted_six();
    let shuffled = vec![
        s[5].clone(),
        s[3].clone(),
        s[0].clone(),
        s[4].clone(),
        s[2].clone(),
        s[1].clone(),
    ];
    let report = Report::new(shuffled);
    assert_eq!(report.diagnostics(), s.as_slice());
}

// AC2: the code decides between equal time and severity.
#[test]
fn report_sorts_by_code_before_objects() {
    let a = diag(0.0, Severity::Warning, "A_CODE", &["z"], "z");
    let b = diag(0.0, Severity::Warning, "B_CODE", &["a"], "a");
    let report = Report::new(vec![b.clone(), a.clone()]);
    assert_eq!(report.diagnostics(), &[a, b]);
}

// AC2: every permutation of the input gives an identical report.
#[test]
fn report_is_independent_of_input_order() {
    let s = sorted_six();
    let reference = Report::new(s.clone());
    // All 6 rotations of the list and of its reverse (12 distinct orders).
    for reverse in [false, true] {
        for k in 0..s.len() {
            let mut input = s.clone();
            if reverse {
                input.reverse();
            }
            input.rotate_left(k);
            assert_eq!(
                Report::new(input),
                reference,
                "rotation {k}, reversed {reverse}"
            );
        }
    }
}

// AC2: counts() and has_errors() match the contents.
#[test]
fn counts_and_has_errors_match_contents() {
    let report = Report::new(sorted_six());
    assert_eq!(
        report.counts(),
        Counts {
            errors: 5,
            warnings: 1,
            infos: 0
        }
    );
    assert!(report.has_errors());

    let no_errors = Report::new(vec![
        diag(0.0, Severity::Info, "C", &[], "i"),
        diag(0.5, Severity::Warning, "B", &[], "w"),
        diag(1.0, Severity::Info, "A", &[], "i"),
    ]);
    assert_eq!(
        no_errors.counts(),
        Counts {
            errors: 0,
            warnings: 1,
            infos: 2
        }
    );
    assert!(!no_errors.has_errors());

    let empty = Report::new(Vec::new());
    assert_eq!(empty.counts(), Counts::default());
    assert!(!empty.has_errors());
}

fn error_and_warning() -> Vec<Diagnostic> {
    let error = Diagnostic {
        code: "CAMERA_INSIDE_OBJECT",
        severity: Severity::Error,
        objects: vec!["camera".to_owned(), "sofa".to_owned()],
        time_range: TimeRange {
            from_s: 0.0,
            to_s: 2.0,
        },
        message: "camera is 0.20 m inside sofa.".to_owned(),
        fix: "move the camera back by 0.3 m.".to_owned(),
        details: BTreeMap::from([("depth_m", 0.2)]),
    };
    let warning = Diagnostic {
        code: "SUBJECT_CROPPED",
        severity: Severity::Warning,
        objects: vec!["hero".to_owned()],
        time_range: TimeRange {
            from_s: 0.5,
            to_s: 1.25,
        },
        message: "hero is cropped at the top.".to_owned(),
        fix: "tilt the camera up.".to_owned(),
        details: BTreeMap::new(),
    };
    // Warning first: the report must sort.
    vec![warning, error]
}

// AC3: exact text format, including the always-plural summary line.
#[test]
fn to_text_matches_the_exact_format() {
    let report = Report::new(error_and_warning());
    let expected = "error CAMERA_INSIDE_OBJECT [camera, sofa] 0.000-2.000 s: \
                    camera is 0.20 m inside sofa. Fix: move the camera back by 0.3 m.\n\
                    warning SUBJECT_CROPPED [hero] 0.500-1.250 s: \
                    hero is cropped at the top. Fix: tilt the camera up.\n\
                    1 errors, 1 warnings, 0 infos\n";
    assert_eq!(report.to_text(), expected);
}

// AC3: an empty report prints only the summary.
#[test]
fn empty_report_text_is_the_summary_line() {
    assert_eq!(
        Report::new(Vec::new()).to_text(),
        "0 errors, 0 warnings, 0 infos\n"
    );
    assert_eq!(
        Report::default().to_text(),
        "0 errors, 0 warnings, 0 infos\n"
    );
}

// AC3: JSON has the keys diagnostics, errors, warnings, infos.
#[test]
fn report_json_has_diagnostics_and_counts() {
    let report = Report::new(error_and_warning());
    let value = serde_json::to_value(&report).expect("report serialises");
    let object = value.as_object().expect("report is a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["diagnostics", "errors", "infos", "warnings"]);
    assert_eq!(value["errors"], json!(1));
    assert_eq!(value["warnings"], json!(1));
    assert_eq!(value["infos"], json!(0));
    let diagnostics = value["diagnostics"].as_array().expect("array");
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0]["code"], json!("CAMERA_INSIDE_OBJECT"));
    assert_eq!(diagnostics[0]["details"], json!({ "depth_m": 0.2 }));
    assert_eq!(diagnostics[1]["code"], json!("SUBJECT_CROPPED"));
    assert_eq!(diagnostics[1]["severity"], json!("warning"));
}
