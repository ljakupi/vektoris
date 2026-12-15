//! `vektoris preview` end to end (issue #34, AC4–AC6).
//!
//! Runs the real binary on shots written to a temporary directory (primitives and
//! generators only, so the bundled catalog works): a 4 × 2.6 × 4 m room, two boxes and a
//! camera inside the room, output 640 × 360, duration 2 s. Expected sizes come from the
//! #100 layout (gap 8, caption 24, `max(frames, 2)` columns; cell 480 at aspect 16/9 is
//! 480 × 270): two times give a 2·480 + 3·8 = 984 by 2·(270 + 24) + 3·8 = 612 sheet.
//! The CLI has no `image` dependency, so PNG sizes are read from the signature and the
//! IHDR chunk by hand. These tests need a GPU (development machine, Metal).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// Room, two boxes, camera inside the room looking at a box; 640 × 360, 2 s.
const ROOM_SHOT: &str = r##"{
  "shot": "preview_room",
  "duration_s": 2.0,
  "fps": 24,
  "output": { "width_px": 640, "height_px": 360 },
  "set": [
    { "id": "room", "generator": "room", "size_m": [4.0, 2.6, 4.0] },
    { "id": "box_a", "primitive": "box", "size_m": [0.6, 0.6, 0.6], "color": "#8a6a3b", "position_m": [-0.8, 0.0, -0.8] },
    { "id": "box_b", "primitive": "box", "size_m": [0.4, 0.8, 0.4], "color": "#3b6a8a", "position_m": [0.8, 0.0, -1.0] }
  ],
  "camera": { "position_m": [0.0, 1.5, 1.5], "look_at": "box_a" }
}"##;

/// Schema errors: a non-snake_case shot name and an unsupported fps.
const SCHEMA_ERROR_SHOT: &str = r#"{
  "shot": "Kitchen",
  "duration_s": 2.0,
  "fps": 23,
  "output": { "width_px": 640, "height_px": 360 },
  "set": [
    { "id": "box", "primitive": "box", "size_m": [1.0, 1.0, 1.0], "position_m": [0.0, 0.0, 0.0] }
  ],
  "camera": { "position_m": [3.0, 1.5, 4.0], "look_at": "box" }
}"#;

/// An expected output file: (kind, time_s, file name, PNG size).
type ExpectedFile = (&'static str, Option<f64>, &'static str, (u32, u32));

/// Expected files of a two-time preview in output order.
const TWO_TIME_FILES: [ExpectedFile; 5] = [
    ("contact_sheet", None, "contact_sheet.png", (984, 612)),
    ("camera", Some(0.0), "camera_00.png", (480, 270)),
    ("camera", Some(1.0), "camera_01.png", (480, 270)),
    ("plan", None, "plan.png", (480, 270)),
    ("elevation", None, "elevation.png", (480, 270)),
];

/// Writes `text` as `shot.json` in a fresh temporary directory.
fn write_shot(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shot.json");
    std::fs::write(&path, text).expect("write shot");
    (dir, path)
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("UTF-8 test path")
}

/// Runs `vektoris preview <shot> --out <out> <extra>...`.
fn run_preview(shot: &Path, out: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vektoris"))
        .args(["preview", path_str(shot), "--out", path_str(out)])
        .args(extra)
        .output()
        .expect("the vektoris binary starts")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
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

/// Width and height of the PNG at `path`, from its signature and IHDR chunk.
fn png_size(path: &Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(
        bytes.len() >= 24,
        "{} is too short for a PNG",
        path.display()
    );
    assert_eq!(
        &bytes[..8],
        b"\x89PNG\r\n\x1a\n",
        "{} has the PNG signature",
        path.display()
    );
    assert_eq!(
        &bytes[12..16],
        b"IHDR",
        "{} starts with IHDR",
        path.display()
    );
    let be =
        |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    (be(16), be(20))
}

/// Sorted file names in `dir`.
fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .into_string()
                .expect("UTF-8 file name")
        })
        .collect();
    names.sort();
    names
}

// AC4: two times exit 0, create exactly the five files in the new output directory, each
// a PNG of the sheet's or panel's size, and print one `wrote <path>` line per file in
// output order.
#[test]
fn writes_sheet_and_panel_files() {
    let (dir, shot) = write_shot(ROOM_SHOT);
    let out = dir.path().join("p");
    let output = run_preview(&shot, &out, &["--time", "0", "--time", "1"]);
    assert_exit(&output, 0, "preview --time 0 --time 1");

    let mut expected_names: Vec<String> = TWO_TIME_FILES
        .iter()
        .map(|(_, _, name, _)| (*name).to_owned())
        .collect();
    expected_names.sort();
    assert_eq!(
        dir_names(&out),
        expected_names,
        "files in {}",
        out.display()
    );

    for (_, _, name, size) in TWO_TIME_FILES {
        assert_eq!(png_size(&out.join(name)), size, "size of {name}");
    }

    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    let expected_lines: Vec<String> = TWO_TIME_FILES
        .iter()
        .map(|(_, _, name, _)| format!("wrote {}", out.join(name).display()))
        .collect();
    assert_eq!(lines, expected_lines, "stdout: {text:?}");
}

// AC5: `--json` prints one document `{"ok": true, "files": [...]}` with five entries in
// the documented order; camera entries carry `time_s`, the others do not.
#[test]
fn json_lists_files_in_order() {
    let (dir, shot) = write_shot(ROOM_SHOT);
    let out = dir.path().join("p");
    let output = run_preview(&shot, &out, &["--time", "0", "--time", "1", "--json"]);
    assert_exit(&output, 0, "preview --json");
    let envelope = json_stdout(&output);
    assert_eq!(envelope["ok"], Value::Bool(true), "envelope: {envelope}");
    let files = envelope["files"]
        .as_array()
        .unwrap_or_else(|| panic!("`files` is an array: {envelope}"));
    assert_eq!(files.len(), 5, "files: {envelope}");
    for (entry, (kind, time_s, name, _)) in files.iter().zip(TWO_TIME_FILES) {
        assert_eq!(entry["kind"], Value::from(kind), "entry {entry}");
        let path = entry["path"]
            .as_str()
            .unwrap_or_else(|| panic!("`path` is a string: {entry}"));
        assert_eq!(
            Path::new(path).as_os_str(),
            out.join(name).as_os_str(),
            "entry {entry}"
        );
        assert!(Path::new(path).is_file(), "{path} was written");
        match time_s {
            Some(t) => assert_eq!(entry["time_s"].as_f64(), Some(t), "entry {entry}"),
            None => assert!(
                entry.get("time_s").is_none(),
                "only camera entries carry time_s: {entry}"
            ),
        }
    }
}

// AC6: a shot with schema errors exits 1; with `--json` stdout is the failure envelope
// and the output directory is not created.
#[test]
fn schema_error_json_creates_no_directory() {
    let (dir, shot) = write_shot(SCHEMA_ERROR_SHOT);
    let out = dir.path().join("p");
    let output = run_preview(&shot, &out, &["--json"]);
    assert_exit(&output, 1, "preview schema-error shot --json");
    let envelope = json_stdout(&output);
    assert_eq!(envelope["ok"], Value::Bool(false), "envelope: {envelope}");
    let codes: Vec<&str> = envelope["errors"]
        .as_array()
        .unwrap_or_else(|| panic!("`errors` is an array: {envelope}"))
        .iter()
        .map(|e| e["code"].as_str().expect("code is a string"))
        .collect();
    for code in ["INVALID_ID", "UNSUPPORTED_FPS"] {
        assert!(codes.contains(&code), "{code} in {envelope}");
    }
    assert!(!out.exists(), "{} must not be created", out.display());
}

// AC6: `--time 5` on a 2 s shot exits 1 with INVALID_TIME (text on stderr).
#[test]
fn time_outside_shot_is_invalid_time() {
    let (dir, shot) = write_shot(ROOM_SHOT);
    let out = dir.path().join("p");
    let output = run_preview(&shot, &out, &["--time", "5"]);
    assert_exit(&output, 1, "preview --time 5");
    let err = stderr(&output);
    assert!(
        err.lines().any(|line| line.contains("INVALID_TIME")),
        "stderr has a line with INVALID_TIME: {err:?}"
    );
}

// AC6: `--time 5 --json` gives the failure envelope with the code INVALID_TIME.
#[test]
fn time_outside_shot_json_envelope() {
    let (dir, shot) = write_shot(ROOM_SHOT);
    let out = dir.path().join("p");
    let output = run_preview(&shot, &out, &["--time", "5", "--json"]);
    assert_exit(&output, 1, "preview --time 5 --json");
    let envelope = json_stdout(&output);
    assert_eq!(envelope["ok"], Value::Bool(false), "envelope: {envelope}");
    assert_eq!(envelope["errors"][0]["code"], Value::from("INVALID_TIME"));
}
