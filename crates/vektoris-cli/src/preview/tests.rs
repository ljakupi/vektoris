//! Unit tests of the pure `preview` helper `output_files` (issue #34, AC7).
//!
//! Sheets are built by hand from the facade re-exports (1 × 1 images; only the panel
//! kinds matter). Expected names come from the issue: `contact_sheet.png`, then
//! `camera_NN.png` per camera panel (index in panel order, at least two digits), then
//! `plan.png` and `elevation.png`, all joined onto the output directory.

use std::path::{Path, PathBuf};

use vektoris::{ContactSheet, Panel, PanelKind, RgbaImage};

use super::output_files;

fn sheet(times_s: &[f64]) -> ContactSheet {
    let panel = |kind| Panel {
        kind,
        x_px: 0,
        y_px: 0,
        image: RgbaImage::new(1, 1),
    };
    let mut panels: Vec<Panel> = times_s
        .iter()
        .map(|&time_s| panel(PanelKind::Camera { time_s }))
        .collect();
    panels.push(panel(PanelKind::Plan));
    panels.push(panel(PanelKind::Elevation));
    ContactSheet {
        image: RgbaImage::new(1, 1),
        panels,
    }
}

/// Asserts one entry: kind, time and path (compared as `OsStr`, see tracker note #104).
fn assert_entry(
    entry: &(String, Option<f64>, PathBuf),
    kind: &str,
    time_s: Option<f64>,
    path: &Path,
) {
    assert_eq!(entry.0, kind, "kind of {entry:?}");
    assert_eq!(entry.1, time_s, "time_s of {entry:?}");
    assert_eq!(entry.2.as_os_str(), path.as_os_str(), "path of {entry:?}");
}

// AC7: a 3-time sheet gives contact_sheet, camera_00…camera_02, plan, elevation, in that
// order, under the output directory, with the camera times.
#[test]
fn three_time_sheet_names() {
    let out = Path::new("previews/run1");
    let files = output_files(&sheet(&[0.0, 1.0, 1.5]), out);
    assert_eq!(files.len(), 6, "files: {files:?}");
    assert_entry(
        &files[0],
        "contact_sheet",
        None,
        &out.join("contact_sheet.png"),
    );
    assert_entry(&files[1], "camera", Some(0.0), &out.join("camera_00.png"));
    assert_entry(&files[2], "camera", Some(1.0), &out.join("camera_01.png"));
    assert_entry(&files[3], "camera", Some(1.5), &out.join("camera_02.png"));
    assert_entry(&files[4], "plan", None, &out.join("plan.png"));
    assert_entry(&files[5], "elevation", None, &out.join("elevation.png"));
}

/// Camera file names of `files` (entries with kind `camera`), as strings.
fn camera_names(files: &[(String, Option<f64>, PathBuf)]) -> Vec<String> {
    files
        .iter()
        .filter(|(kind, _, _)| kind == "camera")
        .map(|(_, _, path)| {
            path.file_name()
                .expect("file name")
                .to_str()
                .expect("UTF-8 name")
                .to_owned()
        })
        .collect()
}

fn times(n: usize) -> Vec<f64> {
    (0..n).map(|i| i as f64 / 100.0).collect()
}

// AC7: up to 99 times (indices 0..=98) and with 100 times (0..=99) every index has two
// digits.
#[test]
fn two_digit_indices_up_to_one_hundred_times() {
    let out = Path::new("out");
    let names = camera_names(&output_files(&sheet(&times(99)), out));
    assert_eq!(names.len(), 99);
    assert_eq!(names[0], "camera_00.png");
    assert_eq!(names[9], "camera_09.png");
    assert_eq!(names[10], "camera_10.png");
    assert_eq!(names[98], "camera_98.png");

    let names = camera_names(&output_files(&sheet(&times(100)), out));
    assert_eq!(names.len(), 100);
    assert_eq!(names[0], "camera_00.png");
    assert_eq!(names[99], "camera_99.png");
}

// AC7: from index 100 on the index uses as many digits as needed; smaller indices keep
// two digits.
#[test]
fn indices_from_one_hundred_use_needed_digits() {
    let out = Path::new("out");
    let files = output_files(&sheet(&times(101)), out);
    let names = camera_names(&files);
    assert_eq!(names.len(), 101);
    assert_eq!(names[0], "camera_00.png");
    assert_eq!(names[99], "camera_99.png");
    assert_eq!(names[100], "camera_100.png");
    // Order and the remaining entries stay as documented.
    assert_eq!(files.len(), 104);
    assert_entry(
        &files[0],
        "contact_sheet",
        None,
        &out.join("contact_sheet.png"),
    );
    assert_entry(
        &files[101],
        "camera",
        Some(1.0),
        &out.join("camera_100.png"),
    );
    assert_entry(&files[102], "plan", None, &out.join("plan.png"));
    assert_entry(&files[103], "elevation", None, &out.join("elevation.png"));
}
