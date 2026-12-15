//! End-to-end tests (issue #23, AC5): every shot in `e2e/cases/<case>/` goes through the
//! full facade pipeline (`vektoris::render_shot_still`) and its outcome is compared with
//! the case's `expected.json`.
//!
//! Case layout:
//! - `shot.json` (or `shot.ron`): the shot;
//! - `expected.json`: `{"outcome": "ok"}` (optionally `"golden": "phase2/<case>"`) or
//!   `{"outcome": "error", "codes": ["CODE", ...]}`.
//!
//! `ok`: rendering with `ShotStillOptions::default()` (bundled catalog) succeeds and the
//! image has the shot's `output` size; with `golden`, the image is also compared with
//! `vektoris_testkit::assert_golden(golden, &image, Tolerance::RENDER)`.
//! `error`: the codes of `Error::report()`, in order, equal `codes`.
//!
//! Every file in `examples/shots/` must also pass `vektoris::load_shot`.
//! Cases here use no catalog assets, so they pass with the empty bundled catalog.

use std::path::{Path, PathBuf};

use vektoris::{ShotStillOptions, load_shot, render_shot_still};
use vektoris_testkit::paths::{fixture, workspace_root};
use vektoris_testkit::{Tolerance, assert_golden};

/// Cases that issue #23 adds; later issues add more directories.
const REQUIRED_CASES: [&str; 4] = [
    "primitives_only",
    "missing_asset",
    "invalid_shot",
    "degenerate_camera",
];

/// Every case directory below `e2e/cases/`, sorted by name.
fn case_dirs() -> Vec<PathBuf> {
    let root = fixture("e2e/cases");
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

/// Runs one case; `Err` holds a message that names the case directory.
fn run_case(dir: &Path) -> Result<(), String> {
    let name = dir.display();
    let expected_path = dir.join("expected.json");
    if !expected_path.is_file() {
        return Err(format!("case {name}: missing expected.json"));
    }
    let Some(shot_path) = shot_file(dir) else {
        return Err(format!("case {name}: missing shot.json or shot.ron"));
    };
    let text = std::fs::read_to_string(&expected_path)
        .map_err(|e| format!("case {name}: cannot read expected.json: {e}"))?;
    let expected: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("case {name}: invalid expected.json: {e}"))?;
    let outcome = expected["outcome"].as_str().unwrap_or("");
    let result = render_shot_still(&shot_path, &ShotStillOptions::default());
    match outcome {
        "ok" => {
            let image = result.map_err(|e| {
                let codes: Vec<String> = e.report().into_iter().map(|r| r.code).collect();
                format!("case {name}: expected ok, got error {codes:?}: {e}")
            })?;
            let shot = load_shot(&shot_path)
                .map_err(|e| format!("case {name}: shot does not load: {e}"))?;
            let output = &shot.shot().output;
            if image.dimensions() != (output.width_px, output.height_px) {
                return Err(format!(
                    "case {name}: image is {:?}, shot output is {}x{}",
                    image.dimensions(),
                    output.width_px,
                    output.height_px
                ));
            }
            match &expected["golden"] {
                serde_json::Value::Null => {}
                serde_json::Value::String(golden) => {
                    assert_golden(golden, &image, Tolerance::RENDER);
                }
                other => {
                    return Err(format!(
                        "case {name}: \"golden\" must be a string, got {other}"
                    ));
                }
            }
            Ok(())
        }
        "error" => {
            let Some(codes) = expected["codes"].as_array() else {
                return Err(format!(
                    "case {name}: outcome \"error\" needs a \"codes\" array"
                ));
            };
            let expected_codes: Vec<&str> = codes.iter().filter_map(|c| c.as_str()).collect();
            if expected_codes.len() != codes.len() {
                return Err(format!("case {name}: every code must be a string"));
            }
            match result {
                Ok(_) => Err(format!(
                    "case {name}: expected error {expected_codes:?}, but the render succeeded"
                )),
                Err(e) => {
                    let actual: Vec<String> = e.report().into_iter().map(|r| r.code).collect();
                    if actual == expected_codes {
                        Ok(())
                    } else {
                        Err(format!(
                            "case {name}: expected codes {expected_codes:?}, got {actual:?} ({e})"
                        ))
                    }
                }
            }
        }
        other => Err(format!(
            "case {name}: \"outcome\" must be \"ok\" or \"error\", got {other:?}"
        )),
    }
}

// AC5: every directory in `tests/e2e/cases/` is discovered (including the four cases of
// #23) and passes.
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
    let failures: Vec<String> = dirs.iter().filter_map(|d| run_case(d).err()).collect();
    assert!(
        failures.is_empty(),
        "{} of {} e2e case(s) failed:\n  {}",
        failures.len(),
        dirs.len(),
        failures.join("\n  ")
    );
}

/// A fresh, empty directory below Cargo's per-test temp dir.
fn scratch_case(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("e2e_harness")
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear scratch case");
    }
    std::fs::create_dir_all(&dir).expect("create scratch case");
    dir
}

// AC5: a case directory without `expected.json` fails with a message naming the directory.
#[test]
fn case_without_expected_json_fails_naming_the_directory() {
    let dir = scratch_case("case_without_expected_xyz");
    std::fs::copy(
        fixture("e2e/cases/primitives_only/shot.json"),
        dir.join("shot.json"),
    )
    .expect("copy shot");
    let err = run_case(&dir).expect_err("a case without expected.json must fail");
    assert!(
        err.contains("case_without_expected_xyz") && err.contains("expected.json"),
        "message must name the directory and the missing file: {err}"
    );
}

// AC5: a case directory without a shot file fails with a message naming the directory.
#[test]
fn case_without_shot_file_fails_naming_the_directory() {
    let dir = scratch_case("case_without_shot_xyz");
    std::fs::write(dir.join("expected.json"), "{\"outcome\": \"ok\"}\n").expect("write");
    let err = run_case(&dir).expect_err("a case without a shot file must fail");
    assert!(
        err.contains("case_without_shot_xyz"),
        "message must name the directory: {err}"
    );
}

// AC5: every `*.json` / `*.ron` file in `examples/shots/` passes `load_shot` (vacuously
// true until #103 adds the kitchen shot).
#[test]
fn example_shots_load() {
    let dir = workspace_root().join("examples/shots");
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
    let mut failures = Vec::new();
    for entry in entries {
        let path = entry.expect("directory entry").path();
        let is_shot = path
            .extension()
            .is_some_and(|ext| ext == "json" || ext == "ron");
        if is_shot && let Err(e) = load_shot(&path) {
            failures.push(format!("{}: {e}", path.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "example shots do not load:\n  {}",
        failures.join("\n  ")
    );
}
