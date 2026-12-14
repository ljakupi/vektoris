//! Tests for `Lens` (issue #4, criteria 1 and 2).
//!
//! Expected values are hand-computed from the formulas in the issue:
//! hfov = 2·atan(w / 2f), vfov = 2·atan(tan(hfov/2) / aspect).

use super::Lens;
use crate::camera::CameraError;

fn lens(focal_length_mm: f32) -> Lens {
    Lens {
        focal_length_mm,
        sensor_mm: [36.0, 24.0],
        near_m: 0.05,
        far_m: 500.0,
    }
}

fn assert_near(actual: f32, expected: f32, eps: f32) {
    assert!(
        (actual - expected).abs() <= eps,
        "expected {expected}, got {actual} (eps {eps})"
    );
}

// AC1: 36 mm sensor width, 18 mm lens: 2·atan(36 / 36) = 2·atan(1) = π/2 (90°).
#[test]
fn eighteen_mm_on_36mm_sensor_is_90_degrees() {
    assert_near(
        lens(18.0).horizontal_fov_rad(),
        std::f32::consts::FRAC_PI_2,
        1e-5,
    );
}

// AC1: 50 mm lens: 2·atan(36 / 100) = 2·atan(0.36) = 0.691111 rad = 39.5978°.
#[test]
fn fifty_mm_on_36mm_sensor_is_about_39_6_degrees() {
    let hfov = lens(50.0).horizontal_fov_rad();
    assert_near(hfov, 0.691_111_16, 1e-5);
    assert_near(hfov.to_degrees(), 39.598, 1e-3);
}

// AC1: vertical FOV for 16:9 follows from the horizontal FOV:
// tan(vfov/2) = tan(hfov/2) / aspect = 0.36 · 9/16 = 0.2025 → vfov = 2·atan(0.2025) = 0.399596 rad.
#[test]
fn vertical_fov_16_9_is_consistent_with_horizontal_fov() {
    let l = lens(50.0);
    let vfov = l.vertical_fov_rad(16.0 / 9.0);
    assert_near(vfov, 0.399_596_5, 1e-5);
    // Consistency relation tan(h/2) = aspect · tan(v/2).
    assert_near(
        (l.horizontal_fov_rad() / 2.0).tan(),
        (16.0 / 9.0) * (vfov / 2.0).tan(),
        1e-6,
    );
}

// AC1: horizontal sensor fit — aspect 1 gives vfov == hfov, and the sensor height does not
// change the vertical FOV (it follows the output aspect, not the sensor).
#[test]
fn vertical_fov_follows_output_aspect_not_sensor_height() {
    let l = lens(18.0);
    assert_near(l.vertical_fov_rad(1.0), std::f32::consts::FRAC_PI_2, 1e-5);
    let tall_sensor = Lens {
        sensor_mm: [36.0, 10.0],
        ..l
    };
    // tan(vfov/2) = 1 / 2 → vfov = 2·atan(0.5) = 0.927295 rad.
    assert_near(tall_sensor.vertical_fov_rad(2.0), 0.927_295_2, 1e-5);
    assert_near(l.vertical_fov_rad(2.0), 0.927_295_2, 1e-5);
}

// AC2: a sensible lens validates.
#[test]
fn valid_lens_passes_validation() {
    assert_eq!(lens(35.0).validate(), Ok(()));
    assert_eq!(lens(18.0).validate(), Ok(()));
}

fn assert_invalid(l: Lens, what: &str) {
    match l.validate() {
        Err(CameraError::InvalidLens { .. }) => {}
        other => panic!("{what}: expected InvalidLens, got {other:?}"),
    }
}

// AC2: zero or negative focal length or sensor size is rejected.
#[test]
fn zero_or_negative_values_are_rejected() {
    let base = lens(35.0);
    assert_invalid(
        Lens {
            focal_length_mm: 0.0,
            ..base
        },
        "zero focal length",
    );
    assert_invalid(
        Lens {
            focal_length_mm: -35.0,
            ..base
        },
        "negative focal length",
    );
    assert_invalid(
        Lens {
            sensor_mm: [0.0, 24.0],
            ..base
        },
        "zero sensor width",
    );
    assert_invalid(
        Lens {
            sensor_mm: [36.0, -24.0],
            ..base
        },
        "negative sensor height",
    );
    assert_invalid(
        Lens {
            near_m: 0.0,
            ..base
        },
        "zero near plane",
    );
    assert_invalid(
        Lens {
            near_m: -0.1,
            ..base
        },
        "negative near plane",
    );
}

// AC2: non-finite values are rejected.
#[test]
fn non_finite_values_are_rejected() {
    let base = lens(35.0);
    assert_invalid(
        Lens {
            focal_length_mm: f32::NAN,
            ..base
        },
        "NaN focal length",
    );
    assert_invalid(
        Lens {
            focal_length_mm: f32::INFINITY,
            ..base
        },
        "infinite focal length",
    );
    assert_invalid(
        Lens {
            sensor_mm: [f32::NAN, 24.0],
            ..base
        },
        "NaN sensor width",
    );
    assert_invalid(
        Lens {
            sensor_mm: [36.0, f32::INFINITY],
            ..base
        },
        "infinite sensor height",
    );
    assert_invalid(
        Lens {
            near_m: f32::NAN,
            ..base
        },
        "NaN near plane",
    );
    assert_invalid(
        Lens {
            far_m: f32::INFINITY,
            ..base
        },
        "infinite far plane",
    );
    assert_invalid(
        Lens {
            far_m: f32::NAN,
            ..base
        },
        "NaN far plane",
    );
}

// AC2: near_m >= far_m is rejected.
#[test]
fn near_not_less_than_far_is_rejected() {
    let base = lens(35.0);
    assert_invalid(
        Lens {
            near_m: 10.0,
            far_m: 10.0,
            ..base
        },
        "near == far",
    );
    assert_invalid(
        Lens {
            near_m: 20.0,
            far_m: 10.0,
            ..base
        },
        "near > far",
    );
}
