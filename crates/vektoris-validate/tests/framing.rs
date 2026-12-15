//! Framing validator (issue #26, AC1–AC7 at crate level).
//!
//! Default set-up (issue "Acceptance criteria"): output 1280×720, default lens (35 mm on a
//! 36 mm wide sensor) and a `1 × 1 × 1` box with its ground point at the origin, so it
//! spans x, z ∈ [−0.5, 0.5] and y ∈ [0, 1]. Half-angle tangents of the default lens:
//! horizontal 36 / 70 = 0.514286, vertical 0.514286 · 720 / 1280 = 0.289286.
//! Expected pixel boxes come from `Camera::project` of the box corners (a box's vertex set
//! is its 8 corners), cross-checked with hand-computed constants.

#[expect(
    dead_code,
    reason = "framing tests do not use every TestScene helper (add_room)"
)]
mod common;

use common::TestScene;
use vektoris_camera::{Camera, Lens};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Vec2, Vec3};
use vektoris_validate::framing::{CROP_TOLERANCE_PX, MIN_SCREEN_FRACTION};
use vektoris_validate::{
    Diagnostic, Framing, ObjectKind, Severity, TimeRange, ValidationContext, ValidationInput,
    Validator, default_validators,
};

const OUT_OF_FRAME: &str = "FRAMING_SUBJECT_OUT_OF_FRAME";
const CROPPED: &str = "FRAMING_SUBJECT_CROPPED";
const TOO_SMALL: &str = "FRAMING_SUBJECT_TOO_SMALL";

const W: f32 = 1280.0;
const H: f32 = 720.0;
/// Half-angle tangents of the default lens at 1280×720 (see the module doc).
const TAN_H: f32 = 36.0 / 70.0;
const TAN_V: f32 = TAN_H * H / W;

/// Runs the framing validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    Framing.check(&ctx, &mut out);
    out
}

/// Runs the framing validator on `ts` with the given required subjects.
fn check(ts: &TestScene, required: &[&str]) -> Vec<Diagnostic> {
    check_input(ts.input(required))
}

/// A scene with one primitive box `"subject"`.
fn subject_scene(
    camera: [f32; 3],
    look_at: [f32; 3],
    size_m: [f32; 3],
    ground_point_m: [f32; 3],
) -> TestScene {
    let mut ts = TestScene::new(camera, look_at);
    ts.add_box(
        "subject",
        ObjectKind::Primitive,
        size_m,
        ground_point_m,
        0.0,
    );
    ts
}

/// A scene with the unit subject box at the origin.
fn unit_scene(camera: [f32; 3], look_at: [f32; 3]) -> TestScene {
    subject_scene(camera, look_at, [1.0; 3], [0.0; 3])
}

/// The 8 corners of the box `[min, max]`.
fn corners(min: [f32; 3], max: [f32; 3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for x in [min[0], max[0]] {
        for y in [min[1], max[1]] {
            for z in [min[2], max[2]] {
                out.push(Vec3::new(x, y, z));
            }
        }
    }
    out
}

/// 2D bounding box (min, max) of the projected points; all must be in front.
fn pixel_box(camera: &Camera, points: &[Vec3]) -> (Vec2, Vec2) {
    let mut min = Vec2::INFINITY;
    let mut max = Vec2::NEG_INFINITY;
    for &p in points {
        let pixel = camera
            .project(p, 1280, 720)
            .expect("test point is in front of the camera")
            .pixel;
        min = min.min(pixel);
        max = max.max(pixel);
    }
    (min, max)
}

/// `area(B ∩ I) / area(B)` for the 1280×720 image.
fn visible_fraction((min, max): (Vec2, Vec2)) -> f64 {
    let lo = min.max(Vec2::ZERO);
    let hi = max.min(Vec2::new(W, H));
    let inside = (hi - lo).max(Vec2::ZERO);
    let whole = max - min;
    f64::from(inside.x * inside.y) / f64::from(whole.x * whole.y)
}

/// Asserts that `found` is exactly one diagnostic with the code's fixed severity, the
/// object `"subject"` and the whole time range of `TestScene`; returns it.
fn single<'a>(found: &'a [Diagnostic], code: &str) -> &'a Diagnostic {
    assert_eq!(found.len(), 1, "expected exactly one {code}, got {found:?}");
    let d = &found[0];
    let severity = match code {
        OUT_OF_FRAME => Severity::Error,
        CROPPED => Severity::Warning,
        TOO_SMALL => Severity::Info,
        other => panic!("unknown code {other}"),
    };
    assert_eq!(d.code, code, "{d:?}");
    assert_eq!(d.severity, severity, "{d:?}");
    assert_eq!(d.objects, ["subject"], "{d:?}");
    assert_eq!(
        d.time_range,
        TimeRange {
            from_s: 0.0,
            to_s: 2.0
        }
    );
    assert!(
        d.message.contains("subject"),
        "the message names the subject: {:?}",
        d.message
    );
    assert!(
        max_decimals(&d.message) <= 2,
        "numbers in the message are rounded to 2 decimals: {:?}",
        d.message
    );
    d
}

/// The largest number of digits after a decimal point in `text`.
fn max_decimals(text: &str) -> usize {
    let mut max = 0;
    let mut current: Option<usize> = None;
    let mut previous = ' ';
    for c in text.chars() {
        current = match current {
            Some(n) if c.is_ascii_digit() => Some(n + 1),
            _ if c == '.' && previous.is_ascii_digit() => Some(0),
            _ => None,
        };
        max = max.max(current.unwrap_or(0));
        previous = c;
    }
    max
}

/// The value of the only detail of `d`, which must be called `key`.
fn only_detail(d: &Diagnostic, key: &str) -> f64 {
    assert_eq!(
        d.details.keys().copied().collect::<Vec<_>>(),
        [key],
        "details of {d:?}"
    );
    d.details[key]
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected} ± {tolerance}, got {actual}"
    );
}

// ---------------------------------------------------------------------------------------
// AC1: framed subject
// ---------------------------------------------------------------------------------------

// AC1: a centred subject 5 m away fills about 22 % of the half width: no diagnostics.
#[test]
fn framed_subject_gives_no_diagnostics() {
    let ts = unit_scene([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
    assert_eq!(check(&ts, &["subject"]), []);
}

// AC1: a camera from `fit_to_bounds` with margin 1 is never reported (tracker #4), for the
// issue's direction and for axis-aligned views.
#[test]
fn fit_to_bounds_camera_gives_no_diagnostics() {
    let bounds = Aabb {
        min: Vec3::new(-0.5, 0.0, -0.5),
        max: Vec3::new(0.5, 1.0, 0.5),
    };
    for direction in [Vec3::new(1.0, 0.6, 1.4), Vec3::Z, Vec3::X, Vec3::Y] {
        let mut ts = unit_scene([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
        ts.scene_mut().camera =
            Camera::fit_to_bounds(&bounds, direction, Lens::default(), 1280.0 / 720.0, 1.0)
                .expect("valid fit");
        assert_eq!(check(&ts, &["subject"]), [], "direction {direction}");
    }
}

// AC1 / Scope: the check uses the projected vertices, not the corners of the world AABB.
// A 1 × 0.2 × 1 box yawed 45° has corners at x = ±√½ (z = 0) and z = ±√½ (x = 0). From
// z = 1.6 the widest vertices are at 0.7071 / (1.6 · 0.514286) = 0.86 of the half width,
// while the AABB corner (√½, ·, √½) would be at 0.7071 / (0.8929 · 0.514286) = 1.54.
#[test]
fn rotated_subject_is_checked_by_its_vertices_not_its_bounds() {
    let mut ts = TestScene::new([0.0, 0.1, 1.6], [0.0, 0.1, 0.0]);
    ts.add_box(
        "subject",
        ObjectKind::Primitive,
        [1.0, 0.2, 1.0],
        [0.0; 3],
        45.0,
    );
    assert_eq!(check(&ts, &["subject"]), []);
}

// ---------------------------------------------------------------------------------------
// AC2: out of frame
// ---------------------------------------------------------------------------------------

fn assert_out_of_frame(ts: &TestScene) {
    let found = check(ts, &["subject"]);
    let d = single(&found, OUT_OF_FRAME);
    assert!(d.details.is_empty(), "OUT_OF_FRAME has no details: {d:?}");
    assert_eq!(
        d.fix,
        "aim the camera at subject (camera.look_at: \"subject\") or move the camera so subject is in view"
    );
}

// AC2: the subject is to the side. Four of its corners (x = 0.5) are 0.5 m in front of the
// camera plane but far outside the image, so the box B does not intersect the image.
#[test]
fn subject_to_the_side_is_out_of_frame() {
    assert_out_of_frame(&unit_scene([0.0, 0.5, 5.0], [10.0, 0.5, 5.0]));
}

// AC2: the subject is behind the camera.
#[test]
fn subject_behind_is_out_of_frame() {
    assert_out_of_frame(&unit_scene([0.0, 0.5, 5.0], [0.0, 0.5, 10.0]));
}

// AC2 / Scope: the subject (depths 4.5 to 5.5 m) is entirely beyond `far_m` = 4 m.
#[test]
fn subject_beyond_the_far_plane_is_out_of_frame() {
    let mut ts = unit_scene([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
    ts.scene_mut().camera.lens.far_m = 4.0;
    assert_out_of_frame(&ts);
}

// ---------------------------------------------------------------------------------------
// AC3: cropped by the image edge
// ---------------------------------------------------------------------------------------

fn assert_cropped(ts: &TestScene, expected_fraction: f64) {
    let found = check(ts, &["subject"]);
    let d = single(&found, CROPPED);
    assert_close(only_detail(d, "visible_fraction"), expected_fraction, 1e-3);
    assert_eq!(
        d.fix,
        "move the camera back, use a shorter focal_length_mm, or aim closer to the centre of subject"
    );
}

// AC3: the camera is yawed by atan(0.9 / 5) (tan = 0.18) with an 85 mm lens (horizontal
// half tangent 36 / 170 = 0.211765). In half widths the corners are, left of the centre:
//   x = −0.5, z = 0.5: (0.18 + 1/9) / (1 − 0.18/9) / 0.211765 = 1.402745 (outermost)
//   x = +0.5, z = 0.5: (0.18 − 1/9) / (1 + 0.18/9) / 0.211765 = 0.318930 (innermost)
// The vertical extent stays inside (0.97 of the half height), so the visible fraction is
// (1 − 0.318930) / (1.402745 − 0.318930) = 0.628401.
#[test]
fn subject_cut_by_the_image_edge_is_cropped() {
    let lens = Lens {
        focal_length_mm: 85.0,
        ..Lens::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 0.5, 5.0), Vec3::new(0.9, 0.5, 0.0), lens)
        .expect("valid camera");
    let mut ts = unit_scene([0.0, 0.5, 5.0], [0.9, 0.5, 0.0]);
    ts.scene_mut().camera = camera;

    let expected = visible_fraction(pixel_box(
        &camera,
        &corners([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]),
    ));
    assert_close(expected, 0.628401, 1e-4);
    assert_cropped(&ts, expected);
}

// AC3 / Scope ("on any side"): looking along −Z, the front face (depth 4.5 m) crosses one
// image edge at a time: the half width there is 4.5 · 0.514286 = 2.31 m and the half height
// 4.5 · 0.289286 = 1.30 m, so shifting the camera by 2.2 m or 1.2 m cuts the box.
#[test]
fn each_image_edge_crops() {
    for (dx, dy) in [(2.2, 0.0), (-2.2, 0.0), (0.0, 1.2), (0.0, -1.2)] {
        let ts = unit_scene([dx, 0.5 + dy, 5.0], [dx, 0.5 + dy, 0.0]);
        let camera = ts.input(&[]).scene.camera;
        let expected = visible_fraction(pixel_box(
            &camera,
            &corners([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]),
        ));
        assert!(
            expected > 0.05 && expected < 0.95,
            "test set-up: ({dx}, {dy}) gives {expected}"
        );
        assert_cropped(&ts, expected);
    }
}

// Scope: `CROP_TOLERANCE_PX` = 0.5. A centred box whose front face (depth 4.5 m) extends
// 0.3 px beyond the left and right edges is fine; with 0.7 px it is cropped.
#[test]
fn crop_tolerance_is_half_a_pixel() {
    assert_eq!(CROP_TOLERANCE_PX, 0.5);
    let scene = |over_px: f32| {
        let half_width = (1.0 + over_px / (W / 2.0)) * 4.5 * TAN_H;
        subject_scene(
            [0.0, 0.5, 5.0],
            [0.0, 0.5, 0.0],
            [2.0 * half_width, 1.0, 1.0],
            [0.0; 3],
        )
    };
    assert_eq!(check(&scene(0.3), &["subject"]), []);
    // B is 1280 + 2 · 0.7 px wide, 1280 of them visible.
    assert_cropped(&scene(0.7), 1280.0 / 1281.4);
}

// ---------------------------------------------------------------------------------------
// AC4: cropped by the near (or far) plane
// ---------------------------------------------------------------------------------------

// AC4: the camera at z = 1 is inside the 1 × 3 × 6 box (z −4 to 2, y −1 to 2). Only the
// far face (depth 5 m) is in front. Its half height is 1.5 / (5 · 0.289286) = 28/27 of the
// image half height, its width fits, so the visible fraction is 27/28.
#[test]
fn subject_around_the_camera_is_cropped_not_out_of_frame() {
    let ts = subject_scene(
        [0.0, 0.5, 1.0],
        [0.0, 0.5, -5.0],
        [1.0, 3.0, 6.0],
        [0.0, -1.0, -1.0],
    );
    assert_cropped(&ts, 27.0 / 28.0);
}

// AC4: near clipping alone is enough. As above but 1 m high: the far face is well inside
// the image, so nothing but the clipped vertices makes it cropped; visible fraction 1.
#[test]
fn near_clipped_vertices_alone_mean_cropped() {
    let ts = subject_scene(
        [0.0, 0.5, 1.0],
        [0.0, 0.5, -5.0],
        [1.0, 1.0, 6.0],
        [0.0, 0.0, -1.0],
    );
    assert_cropped(&ts, 1.0);
}

// AC4 / Scope: vertices between the camera and `near_m` (depth 0.03 m < 0.05 m) are
// near-clipped although `Camera::project` accepts them, and do not count towards B. The box
// spans z −4.03 to 0.97, so its far face (depth 5.03 m) alone is B and fits the image.
#[test]
fn vertices_closer_than_the_near_plane_are_clipped() {
    let ts = subject_scene(
        [0.0, 0.5, 1.0],
        [0.0, 0.5, -5.0],
        [1.0, 1.0, 5.0],
        [0.0, 0.0, -1.53],
    );
    assert_cropped(&ts, 1.0);
}

// Scope: far-clipped vertices mean cropped. `far_m` = 5 m lies inside the box (depths 4.5
// and 5.5 m); the front face fits the image.
#[test]
fn far_clipped_vertices_mean_cropped() {
    let mut ts = unit_scene([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
    ts.scene_mut().camera.lens.far_m = 5.0;
    assert_cropped(&ts, 1.0);
}

// Scope: `visible_fraction` is 1.0 when B has zero area. A flat 2 × 20 m ground seen
// exactly edge-on from y = 0 projects to a horizontal line; its near end is behind the
// camera (z = 10 > 5), its far end (depth 15 m) fits the image width.
#[test]
fn zero_area_box_has_visible_fraction_one() {
    let mut ts = TestScene::new([0.0, 0.0, 5.0], [0.0, 0.0, 0.0]);
    ts.add_ground("subject", [2.0, 20.0]);
    assert_cropped(&ts, 1.0);
}

// ---------------------------------------------------------------------------------------
// AC5: too small
// ---------------------------------------------------------------------------------------

fn assert_too_small(ts: &TestScene, expected_fraction: f64) {
    let found = check(ts, &["subject"]);
    let d = single(&found, TOO_SMALL);
    assert_close(only_detail(d, "screen_fraction"), expected_fraction, 1e-5);
    assert_eq!(
        d.fix,
        "move the camera closer or use a longer focal_length_mm"
    );
}

// AC5: a 5 cm cube 40 m away. Its front face is at depth 39.975 m, so its height is
// 0.05 / (2 · 39.975 · 0.289286) = 0.0021619 of the image height, more than its width
// fraction 0.05 / (2 · 39.975 · 0.514286) = 0.0012161.
#[test]
fn tiny_distant_subject_is_too_small() {
    let ts = subject_scene([0.0, 0.025, 40.0], [0.0, 0.025, 0.0], [0.05; 3], [0.0; 3]);
    assert_too_small(&ts, 0.002_161_9);
}

// AC5 / Scope: the threshold is `MIN_SCREEN_FRACTION` = 0.02 of the larger of the two
// fractions. The front face of a box 0.2 m deep is at depth 9.9 m; a size of
// f · 2 · 9.9 · tan covers the fraction f.
#[test]
fn too_small_threshold_uses_the_larger_fraction() {
    assert_eq!(MIN_SCREEN_FRACTION, 0.02);
    let scene = |width_fraction: f32, height_fraction: f32| {
        let height = height_fraction * 2.0 * 9.9 * TAN_V;
        subject_scene(
            [0.0, height / 2.0, 10.0],
            [0.0, height / 2.0, 0.0],
            [width_fraction * 2.0 * 9.9 * TAN_H, height, 0.2],
            [0.0; 3],
        )
    };
    assert_eq!(check(&scene(0.021, 0.005), &["subject"]), []);
    assert_eq!(check(&scene(0.005, 0.021), &["subject"]), []);
    assert_too_small(&scene(0.019, 0.005), 0.019);
    assert_too_small(&scene(0.005, 0.019), 0.019);
}

// Scope: at most one diagnostic per subject; cropped wins over too small. The 5 cm cube
// (1.6 px wide) is centred on the right image edge: the camera stands 39.975 · 0.514286 =
// 20.5586 m to its left, so about 0.8 px extend beyond the edge.
#[test]
fn cropped_wins_over_too_small() {
    let x = 39.975 * TAN_H;
    let ts = subject_scene([-x, 0.025, 40.0], [-x, 0.025, 0.0], [0.05; 3], [0.0; 3]);
    let found = check(&ts, &["subject"]);
    single(&found, CROPPED);
}

// ---------------------------------------------------------------------------------------
// AC6: several subjects
// ---------------------------------------------------------------------------------------

/// `"in_view"` at the origin in front of the camera, `"subject"` 10 m behind the camera.
fn two_subjects() -> TestScene {
    let mut ts = TestScene::new([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
    ts.add_box("in_view", ObjectKind::Prop, [1.0; 3], [0.0; 3], 0.0);
    ts.add_box(
        "subject",
        ObjectKind::Character,
        [1.0; 3],
        [0.0, 0.0, 15.0],
        0.0,
    );
    ts
}

// AC6: an out-of-view object that is not required is never reported, nor is anything when
// nothing is required.
#[test]
fn subjects_that_are_not_required_are_not_reported() {
    let ts = two_subjects();
    assert_eq!(check(&ts, &["in_view"]), []);
    assert_eq!(check(&ts, &[]), []);
}

// AC6: two required subjects, one in view, one behind the camera: exactly one diagnostic,
// for the latter, whatever the order of the list.
#[test]
fn only_the_subject_out_of_view_is_reported() {
    let ts = two_subjects();
    for required in [["in_view", "subject"], ["subject", "in_view"]] {
        let found = check(&ts, &required);
        single(&found, OUT_OF_FRAME);
    }
}

// AC6: a required subject whose node is hidden has no geometry and gives no diagnostic,
// although its box stands behind the camera.
#[test]
fn hidden_required_subject_gives_no_diagnostic() {
    let mut ts = TestScene::new([0.0, 0.5, 5.0], [0.0, 0.5, 0.0]);
    let node = ts.add_box("subject", ObjectKind::Prop, [1.0; 3], [0.0, 0.0, 15.0], 0.0);
    single(&check(&ts, &["subject"]), OUT_OF_FRAME);
    ts.scene_mut().node_mut(node).visible = false;
    assert_eq!(check(&ts, &["subject"]), []);
}

// Scope: the output size and the time range come from the context. A 4 × 2 × 1 m box fits
// at 720×1280: at depth 4.5 m the half width is 2.31 m (the sensor fit is horizontal) and
// the half height 4.1 m. At 1280×240 the half height is 4.5 · 0.514286 · 240 / 1280 =
// 0.43 m, so it is cropped. The diagnostic covers the context's time range.
#[test]
fn output_size_and_time_range_come_from_the_context() {
    let ts = subject_scene([0.0, 1.0, 5.0], [0.0, 1.0, 0.0], [4.0, 2.0, 1.0], [0.0; 3]);
    let mut portrait = ts.input(&["subject"]);
    portrait.output_px = [720, 1280];
    assert_eq!(check_input(portrait), []);

    let mut wide = ts.input(&["subject"]);
    wide.output_px = [1280, 240];
    wide.time_range = TimeRange {
        from_s: 0.5,
        to_s: 1.5,
    };
    let found = check_input(wide);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, CROPPED);
    assert_eq!(
        found[0].time_range,
        TimeRange {
            from_s: 0.5,
            to_s: 1.5
        }
    );
}

// ---------------------------------------------------------------------------------------
// AC7: registry
// ---------------------------------------------------------------------------------------

// AC7: `default_validators()` contains the framing validator exactly once.
#[test]
fn framing_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "framing").count(),
        1,
        "registered validators: {names:?}"
    );
}

// AC7: the name is `"framing"` and `codes()` lists exactly the three codes.
#[test]
fn name_and_codes() {
    assert_eq!(Framing.name(), "framing");
    let mut codes = Framing.codes().to_vec();
    codes.sort_unstable();
    assert_eq!(codes, [CROPPED, OUT_OF_FRAME, TOO_SMALL]);
}
