//! Camera clearance validator (issue #27, AC1–AC7 at crate level).
//!
//! Default set-up: a `1 × 1 × 1` box `"box"` with its ground point at the origin, so it
//! spans x, z ∈ [−0.5, 0.5] and y ∈ [0, 1]. All distances are hand-computed from the
//! camera position and the axis-aligned faces. The shot-level cases are
//! `tests/validators/cases/clearance_*`.

mod common;

use common::TestScene;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::transform::Transform;
use vektoris_scene::{Primitive, primitive_mesh};
use vektoris_validate::clearance::{GROUND_TOLERANCE_M, MIN_CLEARANCE_M};
use vektoris_validate::{
    CameraClearance, Diagnostic, ObjectKind, Severity, TimeRange, ValidationContext,
    ValidationInput, Validator, default_validators, run_validators,
};

const INSIDE: &str = "CAMERA_INSIDE_OBJECT";
const BELOW_GROUND: &str = "CAMERA_BELOW_GROUND";
const TOO_CLOSE: &str = "CAMERA_TOO_CLOSE";

/// Runs the clearance validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    CameraClearance.check(&ctx, &mut out);
    out
}

/// Runs the clearance validator on `ts`; clearance needs no required subjects.
fn check(ts: &TestScene) -> Vec<Diagnostic> {
    check_input(ts.input(&[]))
}

/// A scene with the unit box `"box"` at the origin.
fn box_scene(camera: [f32; 3], look_at: [f32; 3]) -> TestScene {
    let mut ts = TestScene::new(camera, look_at);
    ts.add_box("box", ObjectKind::Primitive, [1.0; 3], [0.0; 3], 0.0);
    ts
}

/// A scene with only the room `"room"`, interior `4 × 2.5 × 3`, at the origin: interior
/// x ∈ [−2, 2], y ∈ [0, 2.5], z ∈ [−1.5, 1.5], walls and floor slab 0.1 m thick outside it.
fn room_scene(camera: [f32; 3], look_at: [f32; 3]) -> TestScene {
    let mut ts = TestScene::new(camera, look_at);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
    ts
}

/// Asserts severity, objects and the whole time range of `TestScene`.
fn assert_diagnostic(d: &Diagnostic, code: &str, severity: Severity, objects: &[&str]) {
    assert_eq!(d.code, code, "{d:?}");
    assert_eq!(d.severity, severity, "{d:?}");
    assert_eq!(d.objects, objects, "{d:?}");
    assert_eq!(
        d.time_range,
        TimeRange {
            from_s: 0.0,
            to_s: 2.0
        },
        "{d:?}"
    );
}

/// Asserts that `d` reports the camera inside `id` and its message names a part that
/// starts with `part`.
fn assert_inside(d: &Diagnostic, id: &str, part: &str) {
    assert_diagnostic(d, INSIDE, Severity::Error, &[id]);
    assert!(
        d.message.contains(part),
        "the message names {part}: {:?}",
        d.message
    );
    assert_eq!(d.fix, format!("move the camera out of {id}"));
}

/// Asserts that `d` reports the camera at `distance_m` (±1e-4) from `id`.
fn assert_too_close(d: &Diagnostic, id: &str, distance_m: f64) {
    assert_diagnostic(d, TOO_CLOSE, Severity::Warning, &[id]);
    assert!(
        d.message.contains(id),
        "the message names {id}: {:?}",
        d.message
    );
    assert_eq!(
        d.fix,
        format!("move the camera at least 0.25 m away from {id}")
    );
    assert_only_detail(d, "distance_m", distance_m);
}

/// Asserts that `d` reports the camera below ground at `height_m` (±1e-4).
fn assert_below_ground(d: &Diagnostic, height_m: f64) {
    assert_diagnostic(d, BELOW_GROUND, Severity::Error, &[]);
    assert!(!d.message.trim().is_empty(), "{d:?}");
    assert_eq!(d.fix, "raise camera.position_m[1] above 0");
    assert_only_detail(d, "height_m", height_m);
}

/// The only detail of `d` is called `key` and is `expected` ± 1e-4.
fn assert_only_detail(d: &Diagnostic, key: &str, expected: f64) {
    assert_eq!(
        d.details.keys().copied().collect::<Vec<_>>(),
        [key],
        "details of {d:?}"
    );
    let actual = d.details[key];
    assert!(
        (actual - expected).abs() <= 1e-4,
        "{key}: expected {expected} ± 1e-4, got {actual}"
    );
}

/// The only diagnostic in `found`.
fn single(found: &[Diagnostic]) -> &Diagnostic {
    assert_eq!(found.len(), 1, "expected one diagnostic, got {found:?}");
    &found[0]
}

// ---------------------------------------------------------------------------------------
// AC1: clear camera
// ---------------------------------------------------------------------------------------

// AC1: a camera 3.5 m in front of the box gives no diagnostics.
#[test]
fn clear_camera_gives_no_diagnostics() {
    let ts = box_scene([0.0, 1.5, 4.0], [0.0, 0.5, 0.0]);
    assert_eq!(check(&ts), []);
}

// ---------------------------------------------------------------------------------------
// AC2: inside a box
// ---------------------------------------------------------------------------------------

// AC2: inside the box, 0.5 m from every face: exactly one INSIDE_OBJECT.
#[test]
fn camera_inside_a_box_is_reported_once() {
    let ts = box_scene([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    assert_inside(single(&check(&ts)), "box", "box/mesh");
}

// AC2 / Scope: the object the camera is inside is excluded from TOO_CLOSE even when its
// surface is near: the camera is inside the box, 0.1 m behind its +Z face.
#[test]
fn containing_object_is_not_also_too_close() {
    let ts = box_scene([0.0, 0.5, 0.4], [0.0, 0.5, -5.0]);
    assert_inside(single(&check(&ts)), "box", "box/mesh");
}

// Scope: only the containing object is excluded. `"other"` spans x ∈ [0.125, 1.125], so its
// face is 0.125 m from the camera at the centre of `"box"`.
#[test]
fn another_near_object_is_reported_besides_the_containing_one() {
    let mut ts = box_scene([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    ts.add_box("other", ObjectKind::Prop, [1.0; 3], [0.625, 0.0, 0.0], 0.0);
    let found = check(&ts);
    assert_eq!(found.len(), 2, "{found:?}");
    let by_code = |code: &str| {
        found
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("no {code} in {found:?}"))
    };
    assert_inside(by_code(INSIDE), "box", "box/mesh");
    assert_too_close(by_code(TOO_CLOSE), "other", 0.125);
}

// Scope: one INSIDE_OBJECT per containing object, in object-ID order (not insertion order).
#[test]
fn every_containing_object_is_reported_in_id_order() {
    let mut ts = TestScene::new([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    for id in ["zeta", "alpha", "mid"] {
        ts.add_box(id, ObjectKind::Prop, [1.0; 3], [0.0; 3], 0.0);
    }
    let found = check(&ts);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_inside(&found[0], "alpha", "alpha/mesh");
    assert_inside(&found[1], "mid", "mid/mesh");
    assert_inside(&found[2], "zeta", "zeta/mesh");
}

// Scope: one diagnostic per object, also when two of its parts contain the camera.
#[test]
fn object_with_two_containing_parts_is_reported_once() {
    let mut ts = TestScene::new([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    let group = ts.add_box("box", ObjectKind::Prop, [1.0; 3], [0.0; 3], 0.0);
    let grey = LinearRgb {
        r: 0.5,
        g: 0.5,
        b: 0.5,
    };
    let mesh = primitive_mesh(Primitive::Box, Vec3::splat(2.0), grey).expect("valid size");
    let scene = ts.scene_mut();
    let mesh = scene.add_mesh(mesh);
    scene
        .add_node("box/shell", Some(group), Transform::IDENTITY, Some(mesh))
        .expect("part node under its group");
    assert_inside(single(&check(&ts)), "box", "box/");
}

// ---------------------------------------------------------------------------------------
// AC3: rooms
// ---------------------------------------------------------------------------------------

// AC3: inside the north wall slab, z ∈ [−1.6, −1.5].
#[test]
fn camera_inside_a_wall_names_the_wall() {
    let ts = room_scene([0.0, 1.5, -1.55], [0.0, 1.5, 0.0]);
    assert_inside(single(&check(&ts)), "room", "room/wall_north");
}

// AC3: the room's interior is not inside anything, and its centre is 1.5 m from the
// nearest wall and floor.
#[test]
fn camera_in_the_room_interior_gives_no_diagnostics() {
    let ts = room_scene([0.0, 1.5, 0.0], [0.0, 1.5, -1.0]);
    assert_eq!(check(&ts), []);
}

// Scope: only objects of kind Ground are excluded from TOO_CLOSE, rooms count: 0.1 m in
// front of the north wall.
#[test]
fn camera_close_to_a_wall_is_too_close_to_the_room() {
    let ts = room_scene([0.0, 1.5, -1.4], [0.0, 1.5, 0.0]);
    assert_too_close(single(&check(&ts)), "room", 0.1);
}

// ---------------------------------------------------------------------------------------
// AC4: too close
// ---------------------------------------------------------------------------------------

// AC4: 0.1 m in front of the +Z face.
#[test]
fn camera_close_to_a_box_is_too_close() {
    let ts = box_scene([0.0, 0.5, 0.6], [0.0, 0.5, 0.0]);
    assert_too_close(single(&check(&ts)), "box", 0.1);
}

// AC4: 0.3 m is enough; the threshold is `MIN_CLEARANCE_M` = 0.25 m.
#[test]
fn clearance_threshold_is_a_quarter_metre() {
    assert_eq!(MIN_CLEARANCE_M, 0.25);
    for z in [0.8, 0.76] {
        let ts = box_scene([0.0, 0.5, z], [0.0, 0.5, 0.0]);
        assert_eq!(check(&ts), [], "camera at z = {z}");
    }
    let ts = box_scene([0.0, 0.5, 0.74], [0.0, 0.5, 0.0]);
    assert_too_close(single(&check(&ts)), "box", 0.24);
}

// Scope: at most one TOO_CLOSE, for the nearest object, although its ID is the larger one.
// `"zeta"` starts at x = 0.125, `"alpha"` ends at x = −0.1875.
#[test]
fn only_the_nearest_object_is_too_close() {
    let mut ts = TestScene::new([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    ts.add_box(
        "alpha",
        ObjectKind::Prop,
        [1.0; 3],
        [-0.6875, 0.0, 0.0],
        0.0,
    );
    ts.add_box("zeta", ObjectKind::Prop, [1.0; 3], [0.625, 0.0, 0.0], 0.0);
    assert_too_close(single(&check(&ts)), "zeta", 0.125);
}

/// A scene with an open `2 × 2` backdrop `"backdrop"` (kind Primitive) standing at z = 0,
/// x ∈ [−1, 1], y ∈ [0, 2]: the +Y facing plane turned by 90° about X, so it faces +Z.
/// The camera looks along −Z.
fn backdrop_scene(camera: [f32; 3]) -> TestScene {
    let mut ts = TestScene::new(camera, [camera[0], camera[1], camera[2] - 5.0]);
    let group = ts.add_box("backdrop", ObjectKind::Primitive, [1.0; 3], [0.0; 3], 0.0);
    let grey = LinearRgb {
        r: 0.5,
        g: 0.5,
        b: 0.5,
    };
    let mesh =
        primitive_mesh(Primitive::Plane, Vec3::new(2.0, 0.0, 2.0), grey).expect("valid size");
    let scene = ts.scene_mut();
    // Replace the box part by the plane.
    let part = scene
        .draw_list()
        .iter()
        .map(|item| item.node)
        .next()
        .expect("the box part");
    let mesh = scene.add_mesh(mesh);
    scene.node_mut(part).mesh = Some(mesh);
    scene.node_mut(group).local = Transform::new(
        Vec3::new(0.0, 1.0, 0.0),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        Vec3::ONE,
    );
    ts
}

// AC1 / Scope: the clearance is a distance, so it does not depend on which side of an open
// mesh the camera is. 3 m away is clear and 0.1 m is too close, in front and behind.
#[test]
fn open_mesh_clearance_is_the_same_on_both_sides() {
    for side in [1.0, -1.0] {
        let found = check(&backdrop_scene([0.0, 1.0, 3.0 * side]));
        assert_eq!(found, [], "3 m away, side {side}");
        let found = check(&backdrop_scene([0.0, 1.0, 0.1 * side]));
        assert_too_close(single(&found), "backdrop", 0.1);
    }
}

// Scope: the nearest object is reported, also when the camera is 3 m behind an open mesh:
// `"zeta"` (z ∈ [−4.125, −3.125]) is 0.125 m away.
#[test]
fn distant_open_mesh_does_not_hide_a_nearer_object() {
    let mut ts = backdrop_scene([0.0, 1.0, -3.0]);
    ts.add_box(
        "zeta",
        ObjectKind::Prop,
        [1.0, 2.0, 1.0],
        [0.0, 0.0, -3.625],
        0.0,
    );
    assert_too_close(single(&check(&ts)), "zeta", 0.125);
}

// ---------------------------------------------------------------------------------------
// AC5: ground
// ---------------------------------------------------------------------------------------

// AC5: below y = 0, without and with a ground object. With it, the camera is only 0.1 m
// below the plane, which is still not TOO_CLOSE.
#[test]
fn camera_below_ground_is_reported() {
    let ts = box_scene([0.0, -0.5, 4.0], [0.0, 0.5, 0.0]);
    assert_below_ground(single(&check(&ts)), -0.5);

    let mut ts = box_scene([0.0, -0.1, 4.0], [0.0, 0.5, 0.0]);
    ts.add_ground("ground", [20.0, 20.0]);
    assert_below_ground(single(&check(&ts)), -0.1);
}

// AC5: 0.1 m above a ground object: low-angle shots are allowed.
#[test]
fn camera_just_above_a_ground_object_gives_no_diagnostics() {
    let mut ts = box_scene([0.0, 0.1, 4.0], [0.0, 0.5, 0.0]);
    ts.add_ground("ground", [20.0, 20.0]);
    assert_eq!(check(&ts), []);
}

// AC5 / Scope: the ground object is skipped, not the check: 0.05 m above the ground and
// 0.2 m in front of the box, the box is reported.
#[test]
fn near_ground_does_not_hide_a_near_object() {
    let mut ts = box_scene([0.0, 0.05, 0.7], [0.0, 0.5, 0.0]);
    ts.add_ground("ground", [20.0, 20.0]);
    assert_too_close(single(&check(&ts)), "box", 0.2);
}

// Scope: BELOW_GROUND needs `p.y < -GROUND_TOLERANCE_M` (0.001 m).
#[test]
fn ground_tolerance_is_one_millimetre() {
    assert_eq!(GROUND_TOLERANCE_M, 0.001);
    for y in [0.0, -0.0005, -GROUND_TOLERANCE_M] {
        let ts = box_scene([0.0, y, 4.0], [0.0, 0.5, 0.0]);
        assert_eq!(check(&ts), [], "camera at y = {y}");
    }
    let ts = box_scene([0.0, -0.002, 4.0], [0.0, 0.5, 0.0]);
    assert_below_ground(single(&check(&ts)), -0.002);
}

// Scope: the checks are independent. In the room's floor slab (y ∈ [−0.1, 0]) the camera is
// both below ground and inside the room.
#[test]
fn camera_in_the_floor_slab_is_below_ground_and_inside_the_room() {
    let ts = room_scene([0.0, -0.05, 0.0], [0.0, 1.5, -1.0]);
    let found = check(&ts);
    assert_eq!(found.len(), 2, "{found:?}");
    for d in &found {
        match d.code {
            BELOW_GROUND => assert_below_ground(d, -0.05),
            _ => assert_inside(d, "room", "room/floor"),
        }
    }
    assert_ne!(found[0].code, found[1].code, "{found:?}");
}

// ---------------------------------------------------------------------------------------
// AC6: deterministic
// ---------------------------------------------------------------------------------------

/// Two boxes whose faces are exactly 0.125 m left and right of the camera, added in the
/// given order as `(id, side)`.
fn tie_scene(boxes: [(&str, f32); 2]) -> TestScene {
    let mut ts = TestScene::new([0.0, 0.5, 0.0], [0.0, 0.5, -5.0]);
    for (id, side) in boxes {
        ts.add_box(
            id,
            ObjectKind::Prop,
            [1.0; 3],
            [side * 0.625, 0.0, 0.0],
            0.0,
        );
    }
    ts
}

// AC6: a tie goes to the smaller ID, whatever the side or insertion order.
#[test]
fn equally_close_objects_report_the_smaller_id() {
    for boxes in [
        [("alpha", -1.0), ("zeta", 1.0)],
        [("alpha", 1.0), ("zeta", -1.0)],
        [("zeta", -1.0), ("alpha", 1.0)],
        [("zeta", 1.0), ("alpha", -1.0)],
    ] {
        let found = check(&tie_scene(boxes));
        assert_too_close(single(&found), "alpha", 0.125);
    }
}

// AC6: running twice, and building the same scene in another order, gives identical
// reports (values, text and JSON).
#[test]
fn reports_are_identical_across_runs() {
    let report = |ts: &TestScene| {
        let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
        let validators: Vec<Box<dyn Validator>> = vec![Box::new(CameraClearance)];
        run_validators(&ctx, &validators)
    };
    let ts = tie_scene([("alpha", -1.0), ("zeta", 1.0)]);
    let first = report(&ts);
    assert_eq!(first.diagnostics().len(), 1, "{first:?}");
    for second in [
        report(&ts),
        report(&tie_scene([("zeta", 1.0), ("alpha", -1.0)])),
    ] {
        assert_eq!(first, second);
        assert_eq!(first.to_text(), second.to_text());
        assert_eq!(
            serde_json::to_string(&first).expect("report serialises"),
            serde_json::to_string(&second).expect("report serialises")
        );
    }
}

// Scope: the diagnostics cover the context's time range.
#[test]
fn time_range_comes_from_the_context() {
    let range = TimeRange {
        from_s: 0.5,
        to_s: 1.5,
    };
    // Below ground; inside the box; 0.1 m in front of the box.
    for camera in [[0.0, -0.5, 4.0], [0.0, 0.5, 0.0], [0.0, 0.5, 0.6]] {
        let ts = box_scene(camera, [0.0, 0.5, -5.0]);
        let mut input = ts.input(&[]);
        input.time_range = range;
        assert_eq!(single(&check_input(input)).time_range, range);
    }
}

// ---------------------------------------------------------------------------------------
// AC7: registry
// ---------------------------------------------------------------------------------------

// AC7: `default_validators()` contains the clearance validator exactly once.
#[test]
fn camera_clearance_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "camera_clearance").count(),
        1,
        "registered validators: {names:?}"
    );
}

// Scope / AC7: the name is `"camera_clearance"` and `codes()` lists exactly the three codes.
#[test]
fn name_and_codes() {
    assert_eq!(CameraClearance.name(), "camera_clearance");
    let mut codes = CameraClearance.codes().to_vec();
    codes.sort_unstable();
    assert_eq!(codes, [BELOW_GROUND, INSIDE, TOO_CLOSE]);
}
