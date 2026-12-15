//! `preview_shot` through the facade only (issue #34, AC1–AC3).
//!
//! The shot (primitives and generators only, so the bundled catalog works) is written to
//! a temporary directory: a 4 × 2.6 × 4 m room, two boxes and a camera inside the room,
//! output 640 × 360, duration 2 s. Expected sizes come from the contact sheet layout of
//! #100: gap 8 px, caption strip 24 px, `max(frames, 2)` columns, cell height
//! `round(cell_width / aspect)`; so for cell width 480 and aspect 16/9 the cell is
//! 480 × 270 and the sheet is `cols·480 + (cols + 1)·8` wide and `2·(270 + 24) + 3·8 = 612`
//! high. These tests need a GPU (development machine, Metal), like `shot_still.rs`.

use std::path::PathBuf;

use vektoris::{ContactSheet, Error, PanelKind, PreviewOptions, Shading, preview_shot};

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

/// Writes `ROOM_SHOT` as `shot.json` in a fresh temporary directory.
fn room_shot() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shot.json");
    std::fs::write(&path, ROOM_SHOT).expect("write shot");
    (dir, path)
}

fn kinds(sheet: &ContactSheet) -> Vec<PanelKind> {
    sheet.panels.iter().map(|p| p.kind).collect()
}

fn assert_panel_sizes(sheet: &ContactSheet, width_px: u32, height_px: u32) {
    for (i, panel) in sheet.panels.iter().enumerate() {
        assert_eq!(
            panel.image.dimensions(),
            (width_px, height_px),
            "panel {i} ({:?}) size",
            panel.kind
        );
    }
}

// AC1: the documented defaults.
#[test]
fn default_options_are_documented_values() {
    let expected = PreviewOptions {
        times_s: vec![0.0],
        cell_width_px: 480,
        shading: Shading::Flat,
        labels: true,
        catalog: None,
    };
    assert_eq!(PreviewOptions::default(), expected);
}

// AC1: defaults give 3 panels (camera at 0 s, plan, elevation) on a 984 × 612 sheet
// (2 columns: 2·480 + 3·8 = 984; 2·(270 + 24) + 3·8 = 612), each panel 480 × 270.
#[test]
fn default_preview_has_three_panels_and_layout_size() {
    let (_dir, shot) = room_shot();
    let sheet = preview_shot(&shot, &PreviewOptions::default()).expect("preview succeeds");
    assert_eq!(
        kinds(&sheet),
        [
            PanelKind::Camera { time_s: 0.0 },
            PanelKind::Plan,
            PanelKind::Elevation
        ]
    );
    assert_eq!(sheet.image.dimensions(), (984, 612), "sheet size");
    assert_panel_sizes(&sheet, 480, 270);
}

// AC1: the options reach the sheet: cell width 320 at aspect 16/9 gives 320 × 180 cells
// and a 2·320 + 3·8 = 664 by 2·(180 + 24) + 3·8 = 432 sheet; clay shading and no labels
// are accepted.
#[test]
fn cell_width_option_sets_panel_and_sheet_size() {
    let (_dir, shot) = room_shot();
    let options = PreviewOptions {
        cell_width_px: 320,
        shading: Shading::Clay,
        labels: false,
        ..PreviewOptions::default()
    };
    let sheet = preview_shot(&shot, &options).expect("preview succeeds");
    assert_eq!(sheet.panels.len(), 3);
    assert_eq!(sheet.image.dimensions(), (664, 432), "sheet size");
    assert_panel_sizes(&sheet, 320, 180);
}

// AC2: three times on a 2 s shot give 5 panels, camera panels in the given order with
// their times, then plan and elevation; 3 columns: 3·480 + 4·8 = 1472 wide.
#[test]
fn several_times_give_camera_panels_in_order() {
    let (_dir, shot) = room_shot();
    let options = PreviewOptions {
        times_s: vec![0.0, 1.0, 1.5],
        ..PreviewOptions::default()
    };
    let sheet = preview_shot(&shot, &options).expect("preview succeeds");
    assert_eq!(
        kinds(&sheet),
        [
            PanelKind::Camera { time_s: 0.0 },
            PanelKind::Camera { time_s: 1.0 },
            PanelKind::Camera { time_s: 1.5 },
            PanelKind::Plan,
            PanelKind::Elevation
        ]
    );
    assert_eq!(sheet.image.dimensions(), (1472, 612), "sheet size");
    assert_panel_sizes(&sheet, 480, 270);
}

/// Asserts `preview_shot` with `times_s` fails with `InvalidTime` for the 2 s shot and
/// reports `INVALID_TIME`; returns the reported `time_s`.
fn invalid_time(times_s: Vec<f64>) -> f64 {
    let (_dir, shot) = room_shot();
    let options = PreviewOptions {
        times_s: times_s.clone(),
        ..PreviewOptions::default()
    };
    let err = match preview_shot(&shot, &options) {
        Ok(sheet) => panic!(
            "times {times_s:?}: expected InvalidTime, got a sheet with {} panels",
            sheet.panels.len()
        ),
        Err(err) => err,
    };
    let codes: Vec<String> = err.report().into_iter().map(|r| r.code).collect();
    assert_eq!(codes, ["INVALID_TIME"], "times {times_s:?}: {err}");
    match err {
        Error::InvalidTime { time_s, duration_s } => {
            assert_eq!(duration_s, 2.0, "times {times_s:?}: duration_s");
            time_s
        }
        other => panic!("times {times_s:?}: expected InvalidTime, got {other:?}"),
    }
}

// AC3: the end of the shot is excluded ([0, 2) on a 2 s shot).
#[test]
fn time_at_duration_is_invalid() {
    assert_eq!(invalid_time(vec![2.0]), 2.0);
}

// AC3: negative times are invalid.
#[test]
fn negative_time_is_invalid() {
    assert_eq!(invalid_time(vec![-0.5]), -0.5);
}

// AC3: NaN is invalid.
#[test]
fn nan_time_is_invalid() {
    assert!(invalid_time(vec![f64::NAN]).is_nan());
}

// AC3: an empty list is invalid and reports `time_s = NaN`.
#[test]
fn empty_times_are_invalid() {
    assert!(invalid_time(Vec::new()).is_nan());
}

// AC3: one bad time among valid ones fails the whole preview and names that time.
#[test]
fn one_invalid_time_among_valid_ones_is_reported() {
    assert_eq!(invalid_time(vec![0.0, 2.5, 1.0]), 2.5);
}
