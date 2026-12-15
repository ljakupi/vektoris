//! Line-of-sight validator (issue #28, AC1–AC7 at crate level).
//!
//! Default set-up (issue "Acceptance criteria"): output 1280×720, default lens, a
//! `1 × 1 × 1` box `"subject"` with its ground point at the origin (corners x, z = ±0.5,
//! y = 0 and 1) and the camera at `[0, 0.5, 6]` looking along −Z. The front corners are
//! 5.5 m and the back corners 6.5 m in front of the camera.
//!
//! A ray from the camera to a corner crosses the plane `z = 3` at the fraction 3 / 5.5 =
//! 0.545 (front) or 3 / 6.5 = 0.462 (back) of its way, so at x = ±0.273 or ±0.231.
//! Half-angle tangents of the default lens: horizontal 36 / 70 = 0.514286, vertical
//! 0.289286. The shot-level cases are `tests/validators/cases/line_of_sight_*`.

mod common;

use common::TestScene;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_validate::line_of_sight::{
    BLOCKED_BELOW, MAX_SAMPLES, PARTLY_BLOCKED_BELOW, SURFACE_EPSILON_M,
};
use vektoris_validate::{
    Diagnostic, LineOfSight, ObjectKind, SceneObject, Severity, TimeRange, ValidationContext,
    ValidationInput, Validator, default_validators, run_validators,
};

const BLOCKED: &str = "LINE_OF_SIGHT_BLOCKED";
const PARTLY_BLOCKED: &str = "LINE_OF_SIGHT_PARTLY_BLOCKED";

/// Runs the line-of-sight validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    LineOfSight.check(&ctx, &mut out);
    out
}

/// Runs the line-of-sight validator on `ts` with `"subject"` required.
fn check(ts: &TestScene) -> Vec<Diagnostic> {
    check_input(ts.input(&["subject"]))
}

/// The unit box `"subject"` at the origin, seen from `camera`.
fn subject_scene(camera: [f32; 3], look_at: [f32; 3]) -> TestScene {
    let mut ts = TestScene::new(camera, look_at);
    ts.add_box("subject", ObjectKind::Primitive, [1.0; 3], [0.0; 3], 0.0);
    ts
}

/// The issue's set-up: the camera at `[0, 0.5, 6]` looking at `[0, 0.5, 0]`.
fn default_scene() -> TestScene {
    subject_scene([0.0, 0.5, 6.0], [0.0, 0.5, 0.0])
}

/// Adds an axis-aligned occluder box with its ground point at `ground_point_m`.
fn add_occluder(ts: &mut TestScene, id: &str, size_m: [f32; 3], ground_point_m: [f32; 3]) {
    ts.add_box(id, ObjectKind::Primitive, size_m, ground_point_m, 0.0);
}

/// Adds the AC2 occluder `"wall"`, which hides everything behind it.
fn add_wall(ts: &mut TestScene) {
    add_occluder(ts, "wall", [4.0, 3.0, 0.1], [0.0, 0.0, 3.0]);
}

/// Asserts that `found` is exactly one diagnostic with this code, the code's severity,
/// these objects, the whole time range of `TestScene` and exactly the two details.
fn assert_single(
    found: &[Diagnostic],
    code: &str,
    objects: &[&str],
    visible_fraction: f64,
    samples: f64,
) {
    assert_eq!(found.len(), 1, "expected exactly one {code}, got {found:?}");
    let d = &found[0];
    let severity = match code {
        BLOCKED => Severity::Error,
        PARTLY_BLOCKED => Severity::Warning,
        other => panic!("unknown code {other}"),
    };
    assert_eq!(d.code, code, "{d:?}");
    assert_eq!(d.severity, severity, "{d:?}");
    assert_eq!(d.objects, objects, "{d:?}");
    assert_eq!(
        d.time_range,
        TimeRange {
            from_s: 0.0,
            to_s: 2.0
        }
    );
    assert_eq!(
        d.details.keys().copied().collect::<Vec<_>>(),
        ["samples", "visible_fraction"],
        "details of {d:?}"
    );
    assert_eq!(d.details["samples"], samples, "{d:?}");
    assert!(
        (d.details["visible_fraction"] - visible_fraction).abs() <= 1e-6,
        "expected visible_fraction {visible_fraction}: {d:?}"
    );
    assert!(
        d.message.contains(objects[0]),
        "the message names the subject: {:?}",
        d.message
    );
    for id in objects {
        assert!(d.fix.contains(id), "the fix names {id}: {:?}", d.fix);
    }
}

// ---------------------------------------------------------------------------------------
// AC1: nothing between
// ---------------------------------------------------------------------------------------

// AC1: an unobstructed subject gives nothing. Its back corners are hidden by its own front
// face, so this also checks that self-occlusion is ignored.
#[test]
fn unobstructed_subject_gives_no_diagnostics() {
    assert_eq!(check(&default_scene()), []);
}

// AC1: a ground under the subject touches its four bottom corners and does not block them.
// (Counting those contacts would leave 4 of 8 samples visible, a partly blocked subject.)
#[test]
fn ground_under_the_subject_does_not_block() {
    let mut ts = default_scene();
    ts.add_ground("ground", [20.0, 20.0]);
    assert_eq!(check(&ts), []);
}

// AC1 / Scope: `SURFACE_EPSILON_M` = 0.01 along the ray. A 2 mm thin sheet stands close to
// the front face (z = 0.5); the ray to a front corner is 5.5453 m long over 5.5 m of depth.
// - Camera side of the sheet at z = 0.505: hit 0.00504 m before the front corners, ignored;
//   only the 4 back corners are blocked.
// - Camera side at z = 0.52: hit 0.0202 m before the front corners: all 8 are blocked.
#[test]
fn hits_within_the_surface_epsilon_are_ignored() {
    assert_eq!(SURFACE_EPSILON_M, 0.01);
    let scene = |camera_side_z: f32| {
        let mut ts = default_scene();
        add_occluder(
            &mut ts,
            "sheet",
            [4.0, 3.0, 0.002],
            [0.0, 0.0, camera_side_z - 0.001],
        );
        ts
    };
    assert_single(
        &check(&scene(0.505)),
        PARTLY_BLOCKED,
        &["subject", "sheet"],
        0.5,
        8.0,
    );
    assert_single(
        &check(&scene(0.52)),
        BLOCKED,
        &["subject", "sheet"],
        0.0,
        8.0,
    );
}

// ---------------------------------------------------------------------------------------
// AC2: fully blocked
// ---------------------------------------------------------------------------------------

// AC2: the wall hides all 8 corners. The bystander hides nothing and is not listed.
#[test]
fn wall_in_front_blocks_the_subject() {
    let mut ts = default_scene();
    add_wall(&mut ts);
    add_occluder(&mut ts, "bystander", [1.0; 3], [3.0, 0.0, 1.0]);
    let found = check(&ts);
    assert_single(&found, BLOCKED, &["subject", "wall"], 0.0, 8.0);
    assert_eq!(
        found[0].fix,
        "move the camera or wall so the camera sees subject, or raise the camera to look over wall"
    );
}

// Scope: the filter excludes only the subject, so a room blocks as well. From outside, its
// south wall (z = 1.5 to 1.6) hides the subject; from inside a room nothing does, and the
// floor under the subject does not count.
#[test]
fn room_blocks_from_outside_but_not_from_inside() {
    let mut outside = default_scene();
    outside.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
    assert_single(&check(&outside), BLOCKED, &["subject", "room"], 0.0, 8.0);

    let mut inside = default_scene();
    inside.add_room("room", [8.0, 2.5, 14.0], [0.0; 3]);
    assert_eq!(check(&inside), []);
}

// ---------------------------------------------------------------------------------------
// AC3: half blocked
// ---------------------------------------------------------------------------------------

/// Adds the AC3 occluder `"panel"`: x ∈ [−2, 0.1], z ∈ [2.95, 3.05], 2 m tall. Rays to the
/// corners with x = +0.5 pass it at x ≥ 0.5 · 2.95 / 6.5 = 0.227 and miss it.
fn add_panel(ts: &mut TestScene) {
    add_occluder(ts, "panel", [2.1, 2.0, 0.1], [-0.95, 0.0, 3.0]);
}

// AC3: the panel hides exactly the 4 corners with x = −0.5. `samples` is 8 although the
// box mesh has several vertices per corner (duplicates are merged).
#[test]
fn panel_hides_half_of_the_subject() {
    let mut ts = default_scene();
    add_panel(&mut ts);
    assert_single(&check(&ts), PARTLY_BLOCKED, &["subject", "panel"], 0.5, 8.0);
}

// Scope: the samples come from all parts of the subject, merged across parts. A second unit
// box on top of the first shares 4 corners with it: 12 distinct positions, 6 of them at
// x = −0.5. Rays to y = 2 pass the panel at y ≤ 0.5 + 1.5 · 3.05 / 5.5 = 1.33 < 2.
#[test]
fn samples_come_from_all_parts_of_the_subject() {
    let mut ts = TestScene::new([0.0, 0.5, 6.0], [0.0, 0.5, 0.0]);
    let node = ts.add_box("subject", ObjectKind::Prop, [1.0; 3], [0.0; 3], 0.0);
    let scene = ts.scene_mut();
    let mesh = scene
        .draw_list()
        .first()
        .expect("the subject box is drawn")
        .mesh;
    let top = Transform {
        translation: Vec3::Y,
        ..Transform::IDENTITY
    };
    scene
        .add_node("subject/top", Some(node), top, Some(mesh))
        .expect("part node under its group");
    add_panel(&mut ts);
    assert_single(
        &check(&ts),
        PARTLY_BLOCKED,
        &["subject", "panel"],
        0.5,
        12.0,
    );
}

/// Checks a subject whose vertices are `n` points in a row (x ascending from −1 to 1 in
/// steps of 2 / n) at z = 0, behind a thin occluder `"cover"` that hides the `hidden`
/// points with the smallest x.
///
/// The camera is at x = 0, z = 6, so at z = 3 a ray is half way and the cover's edge lies
/// half way to the midpoint between the last hidden and the first visible point. y
/// decreases with x, so sorting by y first reverses the order; the mesh lists the points
/// from the largest x to the smallest.
fn check_row(n: usize, hidden: usize) -> Vec<Diagnostic> {
    let step = 2.0 / n as f32;
    let points: Vec<Vec3> = (0..n)
        .rev()
        .map(|i| {
            let i = i as f32;
            Vec3::new(-1.0 + (i + 0.5) * step, 1.0 - 0.5 * i / n as f32, 0.0)
        })
        .collect();
    let last = n as u32 - 1;
    let indices = (1..last).flat_map(|i| [0, i, i + 1]).collect();
    let grey = LinearRgb {
        r: 0.5,
        g: 0.5,
        b: 0.5,
    };
    let mesh = Mesh::new(points, indices, grey).expect("valid row mesh");

    let mut ts = TestScene::new([0.0, 0.5, 6.0], [0.0, 0.5, 0.0]);
    let edge_x = (-1.0 + hidden as f32 * step) / 2.0;
    add_occluder(
        &mut ts,
        "cover",
        [4.0, 4.0, 0.002],
        [edge_x - 2.0, -1.0, 3.0],
    );
    let scene = ts.scene_mut();
    let mesh = scene.add_mesh(mesh);
    let node = scene
        .add_node("subject", None, Transform::IDENTITY, Some(mesh))
        .expect("subject node");
    let mut input = ts.input(&[]);
    input.objects.push(SceneObject {
        id: "subject".to_owned(),
        node,
        kind: ObjectKind::Prop,
        scale: 1.0,
        catalog: None,
    });
    input.required_in_frame = vec!["subject".to_owned()];
    check_input(input)
}

// AC3 / Scope: below 0.2 visible is blocked, below 0.6 partly blocked, both strict: 1 of 5
// visible is exactly 0.2 (partly blocked), 3 of 5 exactly 0.6 (fine).
#[test]
fn visibility_thresholds() {
    assert_eq!(BLOCKED_BELOW, 0.2);
    assert_eq!(PARTLY_BLOCKED_BELOW, 0.6);
    let objects = ["subject", "cover"];
    assert_single(&check_row(8, 7), BLOCKED, &objects, 0.125, 8.0);
    assert_single(&check_row(5, 4), PARTLY_BLOCKED, &objects, 0.2, 5.0);
    assert_single(&check_row(8, 6), PARTLY_BLOCKED, &objects, 0.25, 8.0);
    assert_single(&check_row(8, 4), PARTLY_BLOCKED, &objects, 0.5, 8.0);
    assert_eq!(check_row(5, 2), []);
    assert_eq!(check_row(8, 3), []);
}

// Scope: more than `MAX_SAMPLES` = 64 positions are thinned to the sorted indices
// `i * n / 64`, i in 0..64.
// - n = 64: all are kept; 63 hidden leave 1 / 64.
// - n = 65: indices 0 to 63; the only visible point (index 64) is dropped.
// - n = 100, 50 hidden: i · 100 / 64 < 50 for i < 32, so 32 of 64 are hidden.
// - n = 100, 99 hidden: the last index is 63 · 100 / 64 = 98, so all 64 are hidden.
#[test]
fn many_vertices_are_thinned_evenly_to_max_samples() {
    assert_eq!(MAX_SAMPLES, 64);
    let objects = ["subject", "cover"];
    assert_single(&check_row(64, 63), BLOCKED, &objects, 1.0 / 64.0, 64.0);
    assert_single(&check_row(65, 64), BLOCKED, &objects, 0.0, 64.0);
    assert_single(&check_row(100, 50), PARTLY_BLOCKED, &objects, 0.5, 64.0);
    assert_single(&check_row(100, 99), BLOCKED, &objects, 0.0, 64.0);
}

// ---------------------------------------------------------------------------------------
// AC4: occluders that are not between camera and subject
// ---------------------------------------------------------------------------------------

// AC4: a wall behind the camera (z = 8) does not block; neither does one behind the subject
// (z = −3), which the rays would only reach beyond the sample points.
#[test]
fn walls_behind_the_camera_or_the_subject_do_not_block() {
    for z in [8.0, -3.0] {
        let mut ts = default_scene();
        add_occluder(&mut ts, "wall", [4.0, 3.0, 0.1], [0.0, 0.0, z]);
        assert_eq!(check(&ts), [], "wall at z = {z}");
    }
}

// Scope: hidden occluders do not block, and a hidden subject (no parts) gives nothing.
#[test]
fn hidden_objects_do_not_count() {
    for hidden in ["subject", "wall"] {
        let mut ts = TestScene::new([0.0, 0.5, 6.0], [0.0, 0.5, 0.0]);
        let subject = ts.add_box("subject", ObjectKind::Prop, [1.0; 3], [0.0; 3], 0.0);
        let wall = ts.add_box(
            "wall",
            ObjectKind::Prop,
            [4.0, 3.0, 0.1],
            [0.0, 0.0, 3.0],
            0.0,
        );
        let node = if hidden == "subject" { subject } else { wall };
        ts.scene_mut().node_mut(node).visible = false;
        assert_eq!(check(&ts), [], "hidden: {hidden}");
    }
}

// ---------------------------------------------------------------------------------------
// AC5: only samples in frame count
// ---------------------------------------------------------------------------------------

// AC5: the camera looks away from the subject, or the subject is beyond `far_m`. Nothing is
// reported although the wall stands between the camera and the subject.
#[test]
fn subject_out_of_frame_gives_no_diagnostic() {
    // Behind the camera; to the side; straight up.
    for look_at in [[0.0, 0.5, 12.0], [10.0, 0.5, 6.0], [0.0, 10.0, 6.0]] {
        let mut ts = subject_scene([0.0, 0.5, 6.0], look_at);
        add_wall(&mut ts);
        assert_eq!(check(&ts), [], "looking at {look_at:?}");
    }
    let mut ts = default_scene();
    add_wall(&mut ts);
    ts.scene_mut().camera.lens.far_m = 5.0;
    assert_eq!(check(&ts), [], "subject beyond the far plane");
}

// AC5 / Scope: samples outside the depth range are not counted. The front corners have
// depth 5.5 m, the back corners 6.5 m; a clip plane at 6 m leaves 4 samples.
#[test]
fn clipped_samples_are_not_counted() {
    for (near_m, far_m) in [(0.05, 6.0), (6.0, 500.0)] {
        let mut ts = default_scene();
        add_wall(&mut ts);
        let lens = &mut ts.scene_mut().camera.lens;
        lens.near_m = near_m;
        lens.far_m = far_m;
        assert_single(&check(&ts), BLOCKED, &["subject", "wall"], 0.0, 4.0);
    }
}

// AC5 / Scope: samples beside the image are not counted. The camera at x = 3 looks along
// −Z; the image's half width is 2.83 m at depth 5.5 and 3.34 m at depth 6.5, so the corners
// x = 0.5 (2.5 m to the left) are in frame and x = −0.5 (3.5 m) are not. At z = 2.95 to
// 3.05 the rays pass at x = 1.61 to 1.87 (in frame) and 1.05 to 1.42 (out of frame).
#[test]
fn samples_beside_the_image_are_not_counted() {
    let scene = |min_x: f32, max_x: f32| {
        let mut ts = subject_scene([3.0, 0.5, 6.0], [3.0, 0.5, 0.0]);
        add_occluder(
            &mut ts,
            "wall",
            [max_x - min_x, 3.0, 0.1],
            [(min_x + max_x) / 2.0, 0.0, 3.0],
        );
        ts
    };
    assert_single(
        &check(&scene(1.5, 2.5)),
        BLOCKED,
        &["subject", "wall"],
        0.0,
        4.0,
    );
    assert_eq!(check(&scene(0.5, 1.5)), []);
}

// AC5 / Scope: samples above or below the image are not counted. From y = 2.2, looking
// along −Z, the image's half height is 1.59 m at depth 5.5 and 1.88 m at depth 6.5: the top
// corners (1.2 m below the axis) are in frame, the bottom corners (2.2 m) are not.
#[test]
fn samples_below_the_image_are_not_counted() {
    let mut ts = subject_scene([0.0, 2.2, 6.0], [0.0, 2.2, 0.0]);
    add_wall(&mut ts);
    assert_single(&check(&ts), BLOCKED, &["subject", "wall"], 0.0, 4.0);
}

// Scope: output size and time range come from the context. At 1280×200 the image's half
// height is 0.514286 · 200 / 1280 = 0.0804 per metre: 0.44 m at depth 5.5 and 0.52 m at
// depth 6.5, so of the corners 0.5 m above and below the axis only the back 4 are in frame.
#[test]
fn output_size_and_time_range_come_from_the_context() {
    let mut ts = default_scene();
    add_wall(&mut ts);
    let mut input = ts.input(&["subject"]);
    input.output_px = [1280, 200];
    assert_single(&check_input(input), BLOCKED, &["subject", "wall"], 0.0, 4.0);

    let range = TimeRange {
        from_s: 0.5,
        to_s: 1.5,
    };
    let mut input = ts.input(&["subject"]);
    input.time_range = range;
    let found = check_input(input);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].time_range, range);
}

// ---------------------------------------------------------------------------------------
// AC6: several blockers and subjects
// ---------------------------------------------------------------------------------------

/// `"a_box"` hides the corners x = −0.5 and `"b_box"` the corners x = +0.5 (they leave a
/// gap of 0.1 m around x = 0), added in the given order.
fn two_blocker_scene(order: [(&str, f32); 2]) -> TestScene {
    let mut ts = default_scene();
    for (id, side) in order {
        add_occluder(&mut ts, id, [2.0, 3.0, 0.1], [side * 1.05, 0.0, 3.0]);
    }
    ts
}

// AC6: both blockers are listed after the subject, sorted by ID, whichever side they stand
// on (so whichever sample is hit first) and whatever the insertion order.
#[test]
fn two_blockers_are_listed_sorted() {
    for order in [
        [("a_box", -1.0), ("b_box", 1.0)],
        [("b_box", 1.0), ("a_box", -1.0)],
        [("b_box", -1.0), ("a_box", 1.0)],
    ] {
        assert_single(
            &check(&two_blocker_scene(order)),
            BLOCKED,
            &["subject", "a_box", "b_box"],
            0.0,
            8.0,
        );
    }
}

// AC6: running twice, and building the same scene in another order, gives identical
// reports (values, text and JSON).
#[test]
fn reports_are_identical_across_runs() {
    let report = |ts: &TestScene| {
        let ctx = ValidationContext::new(ts.input(&["subject"])).expect("valid input");
        let validators: Vec<Box<dyn Validator>> = vec![Box::new(LineOfSight)];
        run_validators(&ctx, &validators)
    };
    let ts = two_blocker_scene([("a_box", -1.0), ("b_box", 1.0)]);
    let first = report(&ts);
    assert_eq!(first.diagnostics().len(), 1, "{first:?}");
    for second in [
        report(&ts),
        report(&two_blocker_scene([("b_box", 1.0), ("a_box", -1.0)])),
    ] {
        assert_eq!(first, second);
        assert_eq!(first.to_text(), second.to_text());
        assert_eq!(
            serde_json::to_string(&first).expect("report serialises"),
            serde_json::to_string(&second).expect("report serialises")
        );
    }
}

// Scope: only required subjects are checked, each on its own; a required subject can block
// another. `"front"` stands where the wall does and is itself in plain view.
#[test]
fn only_required_subjects_are_checked() {
    let mut ts = default_scene();
    add_occluder(&mut ts, "front", [2.0, 1.2, 0.1], [0.0, 0.0, 3.0]);
    assert_eq!(check_input(ts.input(&[])), []);
    assert_eq!(check_input(ts.input(&["front"])), []);
    for required in [["front", "subject"], ["subject", "front"]] {
        assert_single(
            &check_input(ts.input(&required)),
            BLOCKED,
            &["subject", "front"],
            0.0,
            8.0,
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC7: registry
// ---------------------------------------------------------------------------------------

// AC7: `default_validators()` contains the line-of-sight validator exactly once.
#[test]
fn line_of_sight_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "line_of_sight").count(),
        1,
        "registered validators: {names:?}"
    );
}

// Scope / AC7: the name is `"line_of_sight"` and `codes()` lists exactly the two codes.
#[test]
fn name_and_codes() {
    assert_eq!(LineOfSight.name(), "line_of_sight");
    let mut codes = LineOfSight.codes().to_vec();
    codes.sort_unstable();
    assert_eq!(codes, [BLOCKED, PARTLY_BLOCKED]);
}
