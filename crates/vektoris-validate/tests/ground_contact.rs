//! Ground-contact validator (issue #29 with its amendments, AC1–AC8 at crate level).
//!
//! All expected values are hand-computed from box sizes and ground points: an object's
//! bottom is the y of its ground point, a box top is that y plus its height. Support rays
//! start `min(0.25, height / 2)` above the bottom, at the fractions 0.1, 0.5 and 0.9 of the
//! footprint. The shot-level cases are `tests/validators/cases/ground_*_box`.
//!
//! Amendments: (1) an object wins a tie with the implicit ground y = 0, ties are compared
//! within 1e-5 m; (2) below y = 0 the hit may lie up to `TOLERANCE_M` under the object;
//! (3) a surface above the object's bottom that the object merely straddles (a storage box
//! under a table top) is not a support; (4) neither is something the object carries (a ball in
//! a tub), and only skipped objects that reach below the object suppress GROUND_FLOATING.
//!
//! Issue #145: an object that hangs is not floating, the fix of GROUND_FLOATING ends with a
//! wall hint, and a thin object is measured against the surface it is sunk into.

mod common;

use common::TestScene;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_scene::{NodeId, Primitive, primitive_mesh};
use vektoris_validate::ground_contact::{MAX_DROP_M, PROBE_HEIGHT_M, TOLERANCE_M};
use vektoris_validate::{
    Diagnostic, GroundContact, ObjectKind, Severity, TimeRange, ValidationContext, ValidationInput,
    Validator, default_validators, run_validators,
};

const FLOATING: &str = "GROUND_FLOATING";
const SUNK: &str = "GROUND_SUNK";

const PRIMITIVE: ObjectKind = ObjectKind::Primitive;

const GREY: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.5,
    b: 0.5,
};

/// Leg centres of [`add_legged_table`] in the corners: no footprint sample meets a leg.
const CORNER_LEGS: [f32; 2] = [0.58, 0.38];
/// Leg centres such that the four corner samples (±0.48, ±0.32) go through a leg.
const SAMPLED_LEGS: [f32; 2] = [0.485, 0.323];

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// Runs the ground-contact validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    GroundContact.check(&ctx, &mut out);
    out
}

/// Runs the ground-contact validator on `ts`.
fn check(ts: &TestScene) -> Vec<Diagnostic> {
    check_input(ts.input(&[]))
}

/// The diagnostics about `id` (its ID comes first in `objects`).
fn about(ts: &TestScene, id: &str) -> Vec<Diagnostic> {
    check(ts)
        .into_iter()
        .filter(|d| d.objects.first().is_some_and(|o| o == id))
        .collect()
}

fn empty_scene() -> TestScene {
    TestScene::new([0.0, 1.5, 5.0], [0.0, 0.5, 0.0])
}

fn add(ts: &mut TestScene, id: &str, size_m: [f32; 3], ground_point_m: [f32; 3]) -> NodeId {
    ts.add_box(id, PRIMITIVE, size_m, ground_point_m, 0.0)
}

/// A scene with the 0.5 m box `"box"` at height `y`.
fn box_at(y: f32) -> TestScene {
    let mut ts = empty_scene();
    add(&mut ts, "box", [0.5; 3], [0.0, y, 0.0]);
    ts
}

/// AC4: the table box (top at 0.75) and the cup box at `cup`.
fn cup_scene(cup: [f32; 3]) -> TestScene {
    let mut ts = empty_scene();
    add(&mut ts, "table", [1.2, 0.75, 0.8], [0.0; 3]);
    add(&mut ts, "cup", [0.1, 0.12, 0.1], cup);
    ts
}

/// Adds a table with a top (1.2 × `top_m` × 0.8, underside at `leg_m`) on four
/// 0.04 m legs at (±`legs[0]`, ±`legs[1]`), its ground point at `ground_point_m`.
fn add_table(
    ts: &mut TestScene,
    id: &str,
    [leg_m, top_m]: [f32; 2],
    legs: [f32; 2],
    ground_point_m: [f32; 3],
) {
    let group = add(ts, id, [1.2, top_m, 0.8], ground_point_m);
    let leg = primitive_mesh(Primitive::Box, Vec3::new(0.04, leg_m, 0.04), GREY).expect("leg size");
    let scene = ts.scene_mut();
    let top = scene.find_node(&format!("{id}/mesh")).expect("top part");
    scene.node_mut(top).local = Transform::from_translation(Vec3::new(0.0, leg_m, 0.0));
    let leg = scene.add_mesh(leg);
    for (i, (sx, sz)) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let at = Vec3::new(sx * legs[0], 0.0, sz * legs[1]);
        scene
            .add_node(
                format!("{id}/leg_{i}"),
                Some(group),
                Transform::from_translation(at),
                Some(leg),
            )
            .expect("leg under its group");
    }
}

/// [`add_table`] 0.75 m high with a 0.05 m thick top.
fn add_legged_table(ts: &mut TestScene, legs: [f32; 2], ground_point_m: [f32; 3]) {
    add_table(ts, "table", [0.7, 0.05], legs, ground_point_m);
}

/// Asserts that `found` is exactly one warning `code` about `objects` over the whole time
/// range, with only the detail of its code at `distance_m` (±1e-4), a message that names the
/// object and the distance to 2 decimals, and exactly the fix `fix`.
fn assert_single(found: &[Diagnostic], code: &str, objects: &[&str], distance_m: f64, fix: &str) {
    assert_eq!(found.len(), 1, "expected exactly one {code}, got {found:?}");
    let d = &found[0];
    assert_eq!(d.code, code, "{d:?}");
    assert_eq!(d.severity, Severity::Warning, "{d:?}");
    assert_eq!(d.objects, objects, "{d:?}");
    assert_eq!(
        d.time_range,
        TimeRange {
            from_s: 0.0,
            to_s: 2.0
        },
        "{d:?}"
    );
    let key = if code == FLOATING { "gap_m" } else { "depth_m" };
    assert_eq!(d.details.keys().copied().collect::<Vec<_>>(), [key]);
    assert!(
        (d.details[key] - distance_m).abs() <= 1e-4,
        "expected {key} {distance_m} ± 1e-4: {d:?}"
    );
    assert!(d.message.contains(objects[0]), "{:?}", d.message);
    assert!(
        d.message.contains(&format!("{distance_m:.2}")),
        "the message gives {distance_m:.2} m: {:?}",
        d.message
    );
    assert!(!d.message.contains("-0.00"), "{:?}", d.message);
    assert_eq!(d.fix, fix);
}

// ---------------------------------------------------------------------------------------
// AC1: on the ground
// ---------------------------------------------------------------------------------------

// AC1: on the implicit ground, on a ground object and on a room's floor.
#[test]
fn box_on_the_ground_gives_no_diagnostics() {
    assert_eq!(check(&box_at(0.0)), [], "implicit ground");

    let mut ts = box_at(0.0);
    ts.add_ground("ground", [20.0, 20.0]);
    assert_eq!(check(&ts), [], "ground object");

    let mut ts = box_at(0.0);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
    assert_eq!(check(&ts), [], "room floor");
}

// ---------------------------------------------------------------------------------------
// AC2: floating
// ---------------------------------------------------------------------------------------

// AC2: 0.3 m above the implicit ground.
#[test]
fn box_above_the_implicit_ground_floats() {
    assert_single(
        &check(&box_at(0.3)),
        FLOATING,
        &["box"],
        0.3,
        "set box's position_m[1] to 0.00 so it stands on the ground; ignore this if box is mounted on a wall",
    );
}

// AC2 / Scope: distances in messages are rounded to 2 decimals (0.377 → 0.38).
#[test]
fn message_rounds_the_distance() {
    assert_single(
        &check(&box_at(0.377)),
        FLOATING,
        &["box"],
        0.377,
        "set box's position_m[1] to 0.00 so it stands on the ground; ignore this if box is mounted on a wall",
    );
}

// Amendment 1: with a ground object, its hit ties with y = 0 and the object wins.
#[test]
fn ground_object_wins_the_tie_with_the_implicit_ground() {
    for y in [0.4, 0.3, 0.13] {
        let mut ts = box_at(y);
        ts.add_ground("ground", [20.0, 20.0]);
        assert_single(
            &check(&ts),
            FLOATING,
            &["box", "ground"],
            f64::from(y),
            "set box's position_m[1] to 0.00 so it stands on ground; ignore this if box is mounted on a wall",
        );
    }
}

// AC2 / Scope: `TOLERANCE_M` = 0.02 in both directions; only a larger distance is reported.
#[test]
fn tolerance_is_two_centimetres() {
    assert_eq!(TOLERANCE_M, 0.02);
    for y in [0.015, 0.019, TOLERANCE_M, -0.015, -0.019, -TOLERANCE_M] {
        assert_eq!(check(&box_at(y)), [], "box at y = {y}");
    }
    for (y, code) in [(0.022, FLOATING), (-0.022, SUNK)] {
        let found = check(&box_at(y));
        assert_eq!(found.len(), 1, "box at y = {y}: {found:?}");
        assert_eq!(found[0].code, code);
    }
}

// Scope: the implicit ground beats a lower surface: the room floor is at y = −1.
#[test]
fn implicit_ground_is_above_a_lower_floor() {
    let mut ts = box_at(0.3);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, -1.0, 0.0]);
    assert_single(
        &check(&ts),
        FLOATING,
        &["box"],
        0.3,
        "set box's position_m[1] to 0.00 so it stands on the ground; ignore this if box is mounted on a wall",
    );
}

// Scope: rays reach down to `MAX_DROP_M` below y = 0, however high they start: the table
// top (0.75) is 1499.25 m below the box. f32 steps at 1500 are 1.2e-4 m.
#[test]
fn support_is_found_from_any_height() {
    assert_eq!(MAX_DROP_M, 1000.0);
    let mut ts = box_at(1500.0);
    add(&mut ts, "table", [1.2, 0.75, 0.8], [0.0; 3]);
    let found = check(&ts);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, FLOATING);
    assert_eq!(found[0].objects, ["box", "table"]);
    assert!(
        (found[0].details["gap_m"] - 1499.25).abs() <= 1e-2,
        "{found:?}"
    );
}

// ---------------------------------------------------------------------------------------
// AC3: sunk into the ground
// ---------------------------------------------------------------------------------------

// AC3: 0.1 m deep; the ground object is named only if there is one. The other depths
// produce ray heights just above and below 0, which must neither change the support nor
// print "-0.00".
#[test]
fn box_below_ground_level_is_sunk() {
    let fix = "raise box's position_m[1] to 0.00";
    for depth in [0.1_f32, 0.05, 0.13, 0.2, 0.23] {
        let mut ts = box_at(-depth);
        assert_single(&check(&ts), SUNK, &["box"], f64::from(depth), fix);
        ts.add_ground("ground", [20.0, 20.0]);
        assert_single(&check(&ts), SUNK, &["box", "ground"], f64::from(depth), fix);
    }
}

// AC3 / Scope: a room's floor is a support too.
#[test]
fn box_sunk_into_a_room_floor() {
    let mut ts = box_at(-0.1);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
    assert_single(
        &check(&ts),
        SUNK,
        &["box", "room"],
        0.1,
        "raise box's position_m[1] to 0.00",
    );
}

// Scope: rays of an object more than 0.25 m deep start below the ground and hit nothing, so
// it is measured against y = 0 without a support object, even if a ground object exists.
#[test]
fn object_far_below_ground_is_measured_against_zero() {
    for depth in [0.3_f32, 2.0] {
        let mut ts = box_at(-depth);
        ts.add_ground("ground", [20.0, 20.0]);
        assert_single(
            &check(&ts),
            SUNK,
            &["box"],
            f64::from(depth),
            "raise box's position_m[1] to 0.00",
        );
    }
}

// Amendment 2: an object on a floor below y = 0 is fine, within the usual tolerance.
#[test]
fn object_on_a_floor_below_ground_gives_no_diagnostics() {
    for floor in [-2.7_f32, -3.0, -0.9] {
        for dy in [0.0, 0.01, 0.015, -0.01] {
            let mut ts = box_at(floor + dy);
            ts.add_room("room", [4.0, 2.5, 3.0], [0.0, floor, 0.0]);
            assert_eq!(check(&ts), [], "floor {floor}, box {dy} above it");
        }
    }
}

// Amendment 2 / Scope: sunk into a floor below y = 0: measured against that floor. Well above
// it, the floor does not count and the object is measured against y = 0.
#[test]
fn object_off_a_floor_below_ground_is_sunk() {
    let mut ts = box_at(-2.75);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, -2.7, 0.0]);
    assert_single(
        &check(&ts),
        SUNK,
        &["box", "room"],
        0.05,
        "raise box's position_m[1] to -2.70",
    );

    let mut ts = box_at(-2.5);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, -2.7, 0.0]);
    assert_single(
        &check(&ts),
        SUNK,
        &["box"],
        2.5,
        "raise box's position_m[1] to 0.00",
    );
}

// ---------------------------------------------------------------------------------------
// AC4: on a table
// ---------------------------------------------------------------------------------------

// AC4: the cup on the table top.
#[test]
fn cup_on_the_table_gives_no_diagnostics() {
    assert_eq!(check(&cup_scene([0.0, 0.75, 0.0])), []);
}

// AC4: the cup at floor level inside the solid table box: nothing about the cup. (The table
// may be reported, since the cup's top is inside it.)
#[test]
fn cup_inside_the_table_is_not_reported() {
    assert_eq!(about(&cup_scene([0.0; 3]), "cup"), []);
}

// AC4: 0.1 m above the table top.
#[test]
fn cup_above_the_table_floats() {
    assert_single(
        &check(&cup_scene([0.0, 0.85, 0.0])),
        FLOATING,
        &["cup", "table"],
        0.1,
        "set cup's position_m[1] to 0.75 so it stands on table; ignore this if cup is mounted on a wall",
    );
}

// AC4: 0.05 m into the table top (still reported under amendment 3).
#[test]
fn cup_in_the_table_top_is_sunk() {
    assert_single(
        &check(&cup_scene([0.0, 0.7, 0.0])),
        SUNK,
        &["cup", "table"],
        0.05,
        "raise cup's position_m[1] to 0.75",
    );
}

// ---------------------------------------------------------------------------------------
// AC5: footprint samples
// ---------------------------------------------------------------------------------------

// AC5: half over the table edge (x = 0.6); the samples at x = 0.54 and 0.58 find the table.
#[test]
fn cup_over_the_table_edge_gives_no_diagnostics() {
    assert_eq!(check(&cup_scene([0.58, 0.75, 0.0])), []);
}

/// A plate 2 × 0.2 × 1 at `[1, 0.5, −2]` (x ∈ [0, 2], z ∈ [−2.5, −1.5]) over posts, 0.04 m
/// square, given as `(id, x, z, height)`.
fn plate_on_posts(posts: &[(&str, f32, f32, f32)]) -> TestScene {
    let mut ts = empty_scene();
    add(&mut ts, "plate", [2.0, 0.2, 1.0], [1.0, 0.5, -2.0]);
    for &(id, x, z, height) in posts {
        add(&mut ts, id, [0.04, height, 0.04], [x, 0.0, z]);
    }
    ts
}

// Scope: one post of the plate's height under any of the 9 samples supports it: x = 0.2, 1,
// 1.8 and z = −2.4, −2, −1.6. The posts are a few millimetres off the sample, which lies
// within their 0.04 m top.
#[test]
fn each_of_the_nine_samples_finds_a_support() {
    for x in [0.2, 1.0, 1.8] {
        for z in [-2.4, -2.0, -1.6] {
            let ts = plate_on_posts(&[("post", x + 0.007, z + 0.003, 0.5)]);
            assert_eq!(check(&ts), [], "post at sample ({x}, {z})");
        }
    }
}

// Scope: only those 9 points count: posts between them or at the rim are not found.
#[test]
fn posts_between_the_samples_are_not_found() {
    for (x, z) in [(0.6, -2.2), (1.4, -1.8), (1.0, -2.2), (0.05, -2.47)] {
        assert_single(
            &check(&plate_on_posts(&[("post", x, z, 0.5)])),
            FLOATING,
            &["plate"],
            0.5,
            "set plate's position_m[1] to 0.00 so it stands on the ground; ignore this if plate is mounted on a wall",
        );
    }
}

// AC5 / Scope: the highest hit over all samples counts, whichever sample finds it.
#[test]
fn highest_support_over_the_samples_wins() {
    let (first, last) = ((0.207, -2.397), (1.807, -1.597));
    for (high, low) in [(first, last), (last, first)] {
        let ts = plate_on_posts(&[("high", high.0, high.1, 0.4), ("a_low", low.0, low.1, 0.3)]);
        assert_single(
            &check(&ts),
            FLOATING,
            &["plate", "high"],
            0.1,
            "set plate's position_m[1] to 0.40 so it stands on high; ignore this if plate is mounted on a wall",
        );
    }
}

// Scope: equally high supports: the smallest ID wins, whatever the side or insertion order.
#[test]
fn equally_high_supports_report_the_smaller_id() {
    let (left, right) = ((0.207, -1.997), (1.807, -1.997));
    for (alpha, zeta) in [(left, right), (right, left)] {
        let a = ("alpha", alpha.0, alpha.1, 0.375);
        let z = ("zeta", zeta.0, zeta.1, 0.375);
        for posts in [[a, z], [z, a]] {
            assert_single(
                &check(&plate_on_posts(&posts)),
                FLOATING,
                &["plate", "alpha"],
                0.125,
                "set plate's position_m[1] to 0.38 so it stands on alpha; ignore this if plate is mounted on a wall",
            );
        }
    }
}

// Amendment 1: heights within 1e-5 m tie, so rounding does not decide: `"zeta"` is 0.000005 m
// higher than `"alpha"`. A 1 mm higher support does win.
#[test]
fn tie_epsilon_absorbs_rounding_only() {
    for (zeta_height, support) in [(0.300_005, "alpha"), (0.301, "zeta")] {
        let ts = plate_on_posts(&[
            ("alpha", 0.207, -1.997, 0.3),
            ("zeta", 1.807, -1.997, zeta_height),
        ]);
        let found = check(&ts);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].objects, ["plate", support]);
    }
}

// ---------------------------------------------------------------------------------------
// AC6: probe height
// ---------------------------------------------------------------------------------------

// AC6: a chair partly under the table top is not measured against the top above its probe.
#[test]
fn chair_under_a_table_gives_no_diagnostics() {
    let mut ts = empty_scene();
    add(&mut ts, "table", [1.2, 0.75, 0.8], [0.0; 3]);
    add(&mut ts, "chair", [0.45, 0.9, 0.45], [0.0, 0.0, 0.3]);
    assert_eq!(check(&ts), []);
}

// Scope: rays of a 1 m high cabinet start at 0.25 m: it is sunk into a block 0.24 m high, and
// the top of a block 0.26 m high is above the probe.
#[test]
fn probe_of_a_high_object_starts_at_a_quarter_metre() {
    assert_eq!(PROBE_HEIGHT_M, 0.25);
    let scene = |block_height: f32| {
        let mut ts = empty_scene();
        add(&mut ts, "cabinet", [0.5, 1.0, 0.5], [0.0; 3]);
        add(&mut ts, "block", [1.0, block_height, 1.0], [0.0; 3]);
        ts
    };
    assert_single(
        &check(&scene(0.24)),
        SUNK,
        &["cabinet", "block"],
        0.24,
        "raise cabinet's position_m[1] to 0.24",
    );
    assert_eq!(check(&scene(0.26)), []);
}

// Scope: rays of an object 0.2 m high start at half its height, 0.1 m.
#[test]
fn probe_of_a_low_object_starts_at_half_its_height() {
    let scene = |block_height: f32| {
        let mut ts = empty_scene();
        add(&mut ts, "crate", [0.5, 0.2, 0.5], [0.0; 3]);
        add(&mut ts, "block", [1.0, block_height, 1.0], [0.0; 3]);
        ts
    };
    assert_single(
        &about(&scene(0.09), "crate"),
        SUNK,
        &["crate", "block"],
        0.09,
        "raise crate's position_m[1] to 0.09",
    );
    assert_eq!(about(&scene(0.11), "crate"), []);
}

// ---------------------------------------------------------------------------------------
// AC7: checked kinds
// ---------------------------------------------------------------------------------------

// AC7: rooms and grounds at y = 1 are not reported.
#[test]
fn rooms_and_grounds_are_not_checked() {
    let mut ts = empty_scene();
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, 1.0, 0.0]);
    let ground = ts.add_ground("ground", [2.0, 2.0]);
    ts.scene_mut().node_mut(ground).local = Transform::from_translation(Vec3::new(8.0, 1.0, 0.0));
    assert_eq!(check(&ts), []);
}

// Scope: props, characters and primitives are all checked.
#[test]
fn props_characters_and_primitives_are_checked() {
    for kind in [
        ObjectKind::Prop,
        ObjectKind::Character,
        ObjectKind::Primitive,
    ] {
        let mut ts = empty_scene();
        ts.add_box("thing", kind, [0.5; 3], [0.0, 0.3, 0.0], 0.0);
        assert_single(
            &check(&ts),
            FLOATING,
            &["thing"],
            0.3,
            "set thing's position_m[1] to 0.00 so it stands on the ground; ignore this if thing is mounted on a wall",
        );
    }
}

/// Adds a flat `size_xz_m` plane of kind Primitive at height `y`.
fn add_plane(ts: &mut TestScene, id: &str, size_xz_m: [f32; 2], y: f32) {
    add(ts, id, [1.0; 3], [0.0, y, 0.0]);
    let size = Vec3::new(size_xz_m[0], 0.0, size_xz_m[1]);
    let mesh = primitive_mesh(Primitive::Plane, size, GREY).expect("plane size");
    let scene = ts.scene_mut();
    let part = scene
        .find_node(&format!("{id}/mesh"))
        .expect("the box part");
    let mesh = scene.add_mesh(mesh);
    scene.node_mut(part).mesh = Some(mesh);
}

// AC7: a primitive plane (height 0, so its rays start on the surface) on the ground, and on
// a table top.
#[test]
fn flat_plane_on_a_surface_gives_no_diagnostics() {
    let mut ts = empty_scene();
    add_plane(&mut ts, "plane", [2.0, 2.0], 0.0);
    assert_eq!(check(&ts), [], "implicit ground");
    ts.add_ground("ground", [20.0, 20.0]);
    assert_eq!(check(&ts), [], "ground object");

    for height in [0.75, 0.72, 0.43] {
        let mut ts = empty_scene();
        add(&mut ts, "table", [1.2, height, 0.8], [0.0; 3]);
        add_plane(&mut ts, "mat", [0.5, 0.3], height);
        assert_eq!(check(&ts), [], "mat on a table {height} m high");
    }
}

// Scope: objects without geometry (hidden) or without a collision shape are not checked. The
// second box has its bottom at y = 1 and an infinite top, so it has bounds but no shape.
#[test]
fn objects_without_a_shape_are_not_checked() {
    let mut ts = empty_scene();
    let hidden = add(&mut ts, "hidden", [0.5; 3], [0.0, 0.3, 0.0]);
    ts.scene_mut().node_mut(hidden).visible = false;
    assert_eq!(check(&ts), [], "hidden");

    let mut ts = empty_scene();
    add(&mut ts, "endless", [0.5, 3e38, 0.5], [0.0, 1.0, 0.0]);
    let scene = ts.scene_mut();
    let part = scene.find_node("endless/mesh").expect("the box part");
    scene.node_mut(part).local =
        Transform::new(Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 2.0, 1.0));
    let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
    let geometry = ctx.world().object("endless").expect("object");
    assert_eq!(geometry.bounds.expect("bounds").min.y, 1.0, "fixture");
    assert!(!geometry.parts[0].has_shape(), "fixture");
    assert_eq!(check(&ts), [], "no shape");
}

// ---------------------------------------------------------------------------------------
// Amendment 3: low objects under a table
// ---------------------------------------------------------------------------------------

/// Adds an object 0.2 m high under the centre of the table standing at height `y`.
fn add_storage(ts: &mut TestScene, y: f32) {
    add(ts, "storage", [0.4, 0.2, 0.3], [0.0, y, 0.0]);
}

/// Adds a 0.05 m thick rug that covers all 9 table samples (|x| ≤ 0.48, |z| ≤ 0.32) and
/// leaves the corner legs (from |x| = 0.56, |z| = 0.36) free.
fn add_rug(ts: &mut TestScene, y: f32) {
    add(ts, "rug", [1.1, 0.05, 0.7], [0.0, y, 0.0]);
}

// Amendment 3: a storage box or a thick rug between the legs does not support the table: on
// the implicit ground, a ground object, a room's floor (also below y = 0) and a platform.
#[test]
fn low_object_under_a_legged_table_gives_no_diagnostics() {
    type Floor = (&'static str, f32, fn(&mut TestScene));
    let floors: [Floor; 5] = [
        ("implicit ground", 0.0, |_| {}),
        ("ground", 0.0, |ts| {
            ts.add_ground("ground", [20.0, 20.0]);
        }),
        ("room", 0.0, |ts| {
            ts.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
        }),
        ("low room", -2.7, |ts| {
            ts.add_room("room", [4.0, 2.5, 3.0], [0.0, -2.7, 0.0]);
        }),
        ("platform", 0.3, |ts| {
            add(ts, "platform", [2.0, 0.3, 2.0], [0.0; 3]);
        }),
    ];
    for (name, y, add_floor) in floors {
        for (thing, add_thing) in [
            ("storage", add_storage as fn(&mut TestScene, f32)),
            ("rug", add_rug),
        ] {
            let mut ts = empty_scene();
            add_floor(&mut ts);
            add_legged_table(&mut ts, CORNER_LEGS, [0.0, y, 0.0]);
            add_thing(&mut ts, y);
            assert_eq!(check(&ts), [], "{thing} under a table on {name}");
        }
    }
}

// Amendment 3: the ray is cast again until a hit is accepted: two stacked books (tops at 0.2
// and 0.1 above the platform) are both skipped before the platform is found.
#[test]
fn every_straddled_object_is_skipped() {
    let mut ts = empty_scene();
    add(&mut ts, "platform", [2.0, 0.3, 2.0], [0.0; 3]);
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.3, 0.0]);
    add(&mut ts, "book_a", [0.4, 0.1, 0.3], [0.0, 0.3, 0.0]);
    add(&mut ts, "book_b", [0.4, 0.1, 0.3], [0.0, 0.4, 0.0]);
    assert_eq!(check(&ts), []);
}

// Amendment 3: a table 0.1 m above the ground would float, but the storage box (top at 0.2)
// was skipped, so nothing is reported. Without the box it is reported.
#[test]
fn floating_is_suppressed_when_a_hit_was_skipped() {
    let mut ts = empty_scene();
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.1, 0.0]);
    assert_single(
        &check(&ts),
        FLOATING,
        &["table"],
        0.1,
        "set table's position_m[1] to 0.00 so it stands on the ground; ignore this if table is mounted on a wall",
    );
    add_storage(&mut ts, 0.0);
    assert_eq!(check(&ts), []);
}

// Amendment 3: a surface below the table's bottom is accepted without looking at the
// underside: the table floats 0.2 m above the storage box.
#[test]
fn table_floating_above_a_low_object_is_reported() {
    let mut ts = empty_scene();
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.4, 0.0]);
    add_storage(&mut ts, 0.0);
    assert_single(
        &check(&ts),
        FLOATING,
        &["table", "storage"],
        0.2,
        "set table's position_m[1] to 0.20 so it stands on storage; ignore this if table is mounted on a wall",
    );
}

// Amendment 3: only GROUND_FLOATING is suppressed. The table is 0.1 m deep in the ground; the
// book's top (0.1) is above its bottom and is skipped at the centre.
#[test]
fn sunk_is_reported_although_a_hit_was_skipped() {
    let mut ts = empty_scene();
    ts.add_ground("ground", [20.0, 20.0]);
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, -0.1, 0.0]);
    add(&mut ts, "book", [0.4, 0.1, 0.3], [0.0; 3]);
    assert_single(
        &check(&ts),
        SUNK,
        &["table", "ground"],
        0.1,
        "raise table's position_m[1] to 0.00",
    );
}

// Amendment 3: the table's bottom is 0.05 m inside the platform (top at 0.3).
// - Legs on the corner samples: their undersides (0.25) are below the surface, so those
//   samples accept it, although the middle samples skip it.
// - Legs beside the samples: every sample skips the platform (known limit), and the
//   remaining 0.25 m gap to y = 0 is not reported as floating.
#[test]
fn legs_sunk_into_a_platform() {
    let scene = |legs: [f32; 2]| {
        let mut ts = empty_scene();
        add(&mut ts, "platform", [2.0, 0.3, 2.0], [0.0; 3]);
        add_legged_table(&mut ts, legs, [0.0, 0.25, 0.0]);
        ts
    };
    assert_single(
        &check(&scene(SAMPLED_LEGS)),
        SUNK,
        &["table", "platform"],
        0.05,
        "raise table's position_m[1] to 0.30",
    );
    assert_eq!(check(&scene(CORNER_LEGS)), []);
}

// Amendment 3: rooms and grounds always count, wherever the legs are: the floor at y = 0.3 is
// 0.05 m above the table's bottom.
#[test]
fn legs_sunk_into_a_room_or_ground_are_reported() {
    for support in ["room", "ground"] {
        let mut ts = empty_scene();
        if support == "room" {
            ts.add_room("room", [4.0, 2.5, 3.0], [0.0, 0.3, 0.0]);
        } else {
            let ground = ts.add_ground("ground", [20.0, 20.0]);
            ts.scene_mut().node_mut(ground).local =
                Transform::from_translation(Vec3::new(0.0, 0.3, 0.0));
        }
        add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.25, 0.0]);
        assert_single(
            &check(&ts),
            SUNK,
            &["table", support],
            0.05,
            "raise table's position_m[1] to 0.30",
        );
    }
}

// Amendment 3: the underside must be more than `TOLERANCE_M` below the surface. A bench with
// its seat underside at 0.1 stands over a block: 0.11 m high → skipped; 0.13 m high → the
// block is inside the seat.
#[test]
fn underside_is_compared_with_the_tolerance() {
    let scene = |block_height: f32| {
        let mut ts = empty_scene();
        add_table(&mut ts, "bench", [0.1, 0.5], CORNER_LEGS, [0.0; 3]);
        add(&mut ts, "block", [0.4, block_height, 0.3], [0.0; 3]);
        ts
    };
    assert_eq!(check(&scene(0.11)), []);
    assert_single(
        &about(&scene(0.13), "bench"),
        SUNK,
        &["bench", "block"],
        0.13,
        "raise bench's position_m[1] to 0.13",
    );
}

// ---------------------------------------------------------------------------------------
// Amendment 4: things carried by the checked object
// ---------------------------------------------------------------------------------------

/// Adds an object made of boxes, each given as `(size, bottom centre)` relative to
/// `ground_point_m`. A part of height 0 is a single-sheet plane.
fn add_parts(
    ts: &mut TestScene,
    id: &str,
    parts: &[([f32; 3], [f32; 3])],
    ground_point_m: [f32; 3],
) {
    let group = add(ts, id, [1.0; 3], ground_point_m);
    let scene = ts.scene_mut();
    let placeholder = scene.find_node(&format!("{id}/mesh")).expect("box part");
    scene.node_mut(placeholder).visible = false;
    for (i, &(size, at)) in parts.iter().enumerate() {
        let kind = if size[1] == 0.0 {
            Primitive::Plane
        } else {
            Primitive::Box
        };
        let mesh = primitive_mesh(kind, Vec3::from_array(size), GREY).expect("part size");
        let mesh = scene.add_mesh(mesh);
        scene
            .add_node(
                format!("{id}/part_{i}"),
                Some(group),
                Transform::from_translation(Vec3::from_array(at)),
                Some(mesh),
            )
            .expect("part under its group");
    }
}

/// Adds an open container `size_m` with walls `wall_m` thick and a floor `floor_m` thick
/// (0: a single sheet).
fn add_container(
    ts: &mut TestScene,
    id: &str,
    [sx, sy, sz]: [f32; 3],
    [wall_m, floor_m]: [f32; 2],
    ground_point_m: [f32; 3],
) {
    let (wx, wz) = ((sx - wall_m) / 2.0, (sz - wall_m) / 2.0);
    add_parts(
        ts,
        id,
        &[
            ([sx, floor_m, sz], [0.0; 3]),
            ([wall_m, sy, sz], [-wx, 0.0, 0.0]),
            ([wall_m, sy, sz], [wx, 0.0, 0.0]),
            ([sx, sy, wall_m], [0.0, 0.0, -wz]),
            ([sx, sy, wall_m], [0.0, 0.0, wz]),
        ],
        ground_point_m,
    );
}

/// Adds the tub `"tub"`, 2 × 0.6 × 1, with a floor 0.1 m thick. Its centre sample goes
/// through the floor; its other samples (x = ±0.8, z = ±0.4) lie inside the walls too.
fn add_tub(ts: &mut TestScene, y: f32) {
    add_container(ts, "tub", [2.0, 0.6, 1.0], [0.1, 0.1], [0.0, y, 0.0]);
}

/// Replaces the mesh of the box object `id` by a ball of `diameter_m`.
fn make_ball(ts: &mut TestScene, id: &str, diameter_m: f32) {
    let ball = primitive_mesh(Primitive::Sphere, Vec3::splat(diameter_m), GREY).expect("ball size");
    let scene = ts.scene_mut();
    let part = scene.find_node(&format!("{id}/mesh")).expect("box part");
    let ball = scene.add_mesh(ball);
    scene.node_mut(part).mesh = Some(ball);
}

// Amendment 4: a box or ball on the tub's floor (0.1): a low one has its top (0.2) under the
// probe (0.25), the probe starts inside a high one and meets its bottom (0.1). Neither is
// below the floor's own top + 0.02, so the tub carries it.
#[test]
fn content_of_a_tub_is_not_its_support() {
    for size in [0.1, 0.2, 0.4] {
        for ball in [false, true] {
            let mut ts = empty_scene();
            add_tub(&mut ts, 0.0);
            add(&mut ts, "thing", [size; 3], [0.03, 0.1, 0.02]);
            if ball {
                make_ball(&mut ts, "thing", size);
            }
            assert_eq!(check(&ts), [], "size {size}, ball: {ball}");
        }
    }
}

// Amendment 4: a vase on the low board (0.1 to 0.12) of a shelf unit with a higher board.
#[test]
fn item_on_a_low_shelf_board_is_not_a_support() {
    let mut ts = empty_scene();
    add_parts(
        &mut ts,
        "shelf",
        &[
            ([0.02, 1.0, 0.4], [-0.49, 0.0, 0.0]),
            ([0.02, 1.0, 0.4], [0.49, 0.0, 0.0]),
            ([0.96, 0.02, 0.4], [0.0, 0.1, 0.0]),
            ([0.96, 0.02, 0.4], [0.0, 0.5, 0.0]),
        ],
        [0.0; 3],
    );
    add(&mut ts, "vase", [0.1, 0.1, 0.1], [0.02, 0.12, 0.01]);
    assert_eq!(check(&ts), []);
}

// Amendment 4: an item in an open carton whose bottom is a single sheet: there is no next own
// surface above the underside.
#[test]
fn item_in_an_open_box_with_a_sheet_bottom_is_not_a_support() {
    let mut ts = empty_scene();
    add_container(&mut ts, "carton", [0.8, 0.6, 0.4], [0.01, 0.0], [0.0; 3]);
    add(&mut ts, "books", [0.3, 0.2, 0.2], [0.02, 0.0, 0.01]);
    assert_eq!(check(&ts), []);
}

// Amendment 4: a person on the first step of `stairs` 1.2 × 1 × 1.5: 6 steps of 1/6 m and
// 0.25 m depth, so the first tread is at 1/6 m over z ∈ [0.5, 0.75].
#[test]
fn person_on_the_first_step_is_not_a_support() {
    let mut ts = empty_scene();
    add(&mut ts, "stairs", [1.0; 3], [0.0; 3]);
    let mesh = primitive_mesh(Primitive::Stairs, Vec3::new(1.2, 1.0, 1.5), GREY).expect("stairs");
    let scene = ts.scene_mut();
    let part = scene.find_node("stairs/mesh").expect("box part");
    let mesh = scene.add_mesh(mesh);
    scene.node_mut(part).mesh = Some(mesh);
    ts.add_box(
        "person",
        ObjectKind::Character,
        [0.5, 1.7, 0.2],
        [0.02, 1.0 / 6.0, 0.62],
        0.0,
    );
    assert_eq!(check(&ts), []);
}

// Amendment 4: the tub and its content raised by 0.3 m. The content is skipped, but its
// bottom (0.4) is not below the tub's (0.3), so the tub is still reported; the content stands
// on the tub.
#[test]
fn floating_tub_with_content_is_reported() {
    for ball in [false, true] {
        let mut ts = empty_scene();
        add_tub(&mut ts, 0.3);
        add(&mut ts, "thing", [0.2; 3], [0.03, 0.4, 0.02]);
        if ball {
            make_ball(&mut ts, "thing", 0.2);
        }
        assert_single(
            &check(&ts),
            FLOATING,
            &["tub"],
            0.3,
            "set tub's position_m[1] to 0.00 so it stands on the ground; ignore this if tub is mounted on a wall",
        );
        ts.add_ground("ground", [20.0, 20.0]);
        assert_single(
            &check(&ts),
            FLOATING,
            &["tub", "ground"],
            0.3,
            "set tub's position_m[1] to 0.00 so it stands on ground; ignore this if tub is mounted on a wall",
        );
    }
}

// Amendment 4: a storage box between the legs at the table's own height does not reach below
// the table, so a table that floats with it is reported (and so is the storage box).
#[test]
fn table_floating_with_a_low_object_is_reported() {
    let mut ts = empty_scene();
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.3, 0.0]);
    add_storage(&mut ts, 0.3);
    for id in ["table", "storage"] {
        assert_single(
            &about(&ts, id),
            FLOATING,
            &[id],
            0.3,
            &format!(
                "set {id}'s position_m[1] to 0.00 so it stands on the ground; ignore this if {id} is mounted on a wall"
            ),
        );
    }
}

// Amendment 4: one skipped object that reaches below the table is enough to suppress
// GROUND_FLOATING: the storage box (bottom 0) does, the book on top of it (bottom 0.2, above
// the table's 0.1) does not.
#[test]
fn one_skipped_object_reaching_below_suppresses_floating() {
    let mut ts = empty_scene();
    add_legged_table(&mut ts, CORNER_LEGS, [0.0, 0.1, 0.0]);
    add_storage(&mut ts, 0.0);
    add(&mut ts, "book", [0.3, 0.1, 0.2], [0.0, 0.2, 0.0]);
    assert_eq!(check(&ts), []);
}

// Amendment 4, first branch: the table reaches below a hollow mug (floor 0.01 m, open top)
// that is 0.05 m deep in its top, so the mug cannot be carrying it.
#[test]
fn hollow_mug_in_the_table_top_is_sunk() {
    let mut ts = empty_scene();
    add(&mut ts, "table", [1.2, 0.75, 0.8], [0.0; 3]);
    add_container(
        &mut ts,
        "mug",
        [0.1, 0.12, 0.1],
        [0.01, 0.01],
        [0.0, 0.7, 0.0],
    );
    assert_single(
        &check(&ts),
        SUNK,
        &["mug", "table"],
        0.05,
        "raise mug's position_m[1] to 0.75",
    );
}

// Amendment 4: skipping the content does not hide a real support: the tub is 0.05 m deep in a
// platform (top 0.3) and its content stands on the tub's floor (0.35).
#[test]
fn tub_with_content_sunk_into_a_platform_is_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "platform", [3.0, 0.3, 2.0], [0.0; 3]);
    add_tub(&mut ts, 0.25);
    add(&mut ts, "thing", [0.1; 3], [0.03, 0.35, 0.02]);
    assert_single(
        &check(&ts),
        SUNK,
        &["tub", "platform"],
        0.05,
        "raise tub's position_m[1] to 0.30",
    );
}

/// The tub at y = 0 and a block from `bottom` to `top` through its floor.
fn tub_over_block(bottom: f32, top: f32) -> TestScene {
    let mut ts = empty_scene();
    add_tub(&mut ts, 0.0);
    add(
        &mut ts,
        "block",
        [0.4, top - bottom, 0.3],
        [0.03, bottom, 0.02],
    );
    ts
}

// Amendment 4, first branch: "reaches below" needs more than `TOLERANCE_M`. The block's top
// (0.15) is above the tub's floor, so only the first branch can accept it.
#[test]
fn reaching_below_is_compared_with_the_tolerance() {
    assert_eq!(about(&tub_over_block(-0.015, 0.15), "tub"), []);
    assert_single(
        &about(&tub_over_block(-0.03, 0.15), "tub"),
        SUNK,
        &["tub", "block"],
        0.15,
        "raise tub's position_m[1] to 0.15",
    );
}

// Amendment 4, second branch: the block does not reach below the tub, so its top must lie more
// than `TOLERANCE_M` inside the tub's floor (top at 0.1).
#[test]
fn hit_inside_own_material_is_compared_with_the_tolerance() {
    assert_eq!(about(&tub_over_block(0.0, 0.085), "tub"), []);
    assert_single(
        &about(&tub_over_block(0.0, 0.07), "tub"),
        SUNK,
        &["tub", "block"],
        0.07,
        "raise tub's position_m[1] to 0.07",
    );
}

// ---------------------------------------------------------------------------------------
// Issue #145: hanging objects, the wall hint and thin sunk objects
// ---------------------------------------------------------------------------------------

/// Adds a slab 2 × 0.1 × 1 with its underside at y = 1 on two pillars, which stand under the
/// slab's samples at x = ±0.8.
fn add_slab_on_pillars(ts: &mut TestScene) {
    add(ts, "slab", [2.0, 0.1, 1.0], [0.0, 1.0, 0.0]);
    add(ts, "pillar_a", [0.1, 1.0, 0.1], [-0.807, 0.0, 0.003]);
    add(ts, "pillar_b", [0.1, 1.0, 0.1], [0.807, 0.0, 0.003]);
}

// #145 AC2: a box 0.3 m high under the slab: touching (within 0.02 m, above or below the
// underside) it hangs, 0.10 m lower it floats.
#[test]
fn box_touching_the_underside_of_a_slab_is_not_floating() {
    let scene = |top: f32| {
        let mut ts = empty_scene();
        add_slab_on_pillars(&mut ts);
        add(&mut ts, "box", [0.3; 3], [0.1, top - 0.3, 0.05]);
        ts
    };
    for top in [1.0, 0.985, 1.015] {
        assert_eq!(check(&scene(top)), [], "top at {top}");
    }
    for (top, gap_m) in [(0.9, 0.6), (0.97, 0.67)] {
        assert_single(
            &check(&scene(top)),
            FLOATING,
            &["box"],
            gap_m,
            "set box's position_m[1] to 0.00 so it stands on the ground; ignore this if box is \
             mounted on a wall",
        );
    }
}

// #145 AC2: the top that touches may be small and beside the 9 footprint samples: a tray
// 0.6 × 0.05 × 0.6 on a rod 0.04 m thick at (0.17, 0.11).
#[test]
fn object_hanging_by_a_thin_rod_is_not_floating() {
    let mut ts = empty_scene();
    add_slab_on_pillars(&mut ts);
    add_parts(
        &mut ts,
        "fan",
        &[
            ([0.6, 0.05, 0.6], [0.0; 3]),
            ([0.04, 0.25, 0.04], [0.17, 0.05, 0.11]),
        ],
        [0.0, 0.7, 0.0],
    );
    assert_eq!(check(&ts), []);
}

// #145 AC2: a lamp under a beam that itself hangs under the slab.
#[test]
fn object_under_a_hanging_object_is_not_floating() {
    let mut ts = empty_scene();
    add_slab_on_pillars(&mut ts);
    add(&mut ts, "beam", [0.8, 0.1, 0.1], [0.0, 0.9, 0.0]);
    add(&mut ts, "lamp", [0.2, 0.3, 0.2], [0.2, 0.6, 0.0]);
    assert_eq!(check(&ts), []);
}

// #145 Scope: "An object that is sunk is still reported", also if its top touches the slab.
#[test]
fn sunk_object_touching_a_slab_is_reported() {
    let mut ts = empty_scene();
    add_slab_on_pillars(&mut ts);
    add(&mut ts, "platform", [0.6, 0.2, 0.6], [0.0; 3]);
    add(&mut ts, "cabinet", [0.3, 0.85, 0.3], [0.0, 0.15, 0.0]);
    assert_single(
        &check(&ts),
        SUNK,
        &["cabinet", "platform"],
        0.05,
        "raise cabinet's position_m[1] to 0.20",
    );
}

// #145 AC6: something that merely stands on a floating object does not hold it: the stack is
// still reported, at its lowest box.
#[test]
fn floating_stack_is_still_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "low", [0.5; 3], [0.0, 0.3, 0.0]);
    add(&mut ts, "middle", [0.3; 3], [0.0, 0.8, 0.0]);
    add(&mut ts, "high", [0.2; 3], [0.0, 1.1, 0.0]);
    let found = check(&ts);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, FLOATING);
    assert_eq!(found[0].objects, ["low"]);
}

/// Adds a slab 3 × 0.1 × 2 with its underside at y = 2.5 on two pillars, which stand under the
/// slab's samples at x = ±1.2.
fn add_high_slab(ts: &mut TestScene) {
    add(ts, "slab", [3.0, 0.1, 2.0], [0.0, 2.5, 0.0]);
    add(ts, "pillar_a", [0.1, 2.5, 0.1], [-1.207, 0.0, 0.003]);
    add(ts, "pillar_b", [0.1, 2.5, 0.1], [1.207, 0.0, 0.003]);
}

/// Asserts that the scene of `add_scene` gives nothing when `id` hangs (argument 0.0), and that
/// only `id` floats, `gap_m` above the ground, when it is 0.10 m lower (argument 0.1).
fn assert_hangs_only_in_contact(id: &str, gap_m: f64, add_scene: impl Fn(&mut TestScene, f32)) {
    let scene = |drop_m: f32| {
        let mut ts = empty_scene();
        add_scene(&mut ts, drop_m);
        ts
    };
    assert_eq!(check(&scene(0.0)), [], "{id} touches its holder");
    assert_single(
        &check(&scene(0.1)),
        FLOATING,
        &[id],
        gap_m,
        &format!(
            "set {id}'s position_m[1] to 0.00 so it stands on the ground; ignore this if {id} is \
             mounted on a wall"
        ),
    );
}

// #145 Scope, review round 1: a panel 0.8 m square and a box 0.6 m square under the middle of
// a beam 3 m long and 0.1 m wide. The two cross each other: no corner of either lies on the
// other.
#[test]
fn wide_object_under_a_narrow_beam_is_not_floating() {
    for (id, size, x) in [
        ("panel", [0.8, 0.05, 0.8], 0.05),
        ("box", [0.6, 0.3, 0.6], 0.1),
    ] {
        let y = 2.4 - size[1];
        assert_hangs_only_in_contact(id, f64::from(y - 0.1), |ts, drop_m| {
            add(ts, "beam", [3.0, 0.1, 0.1], [0.0, 2.4, 0.0]);
            add(ts, "pillar_a", [0.1, 2.4, 0.1], [-1.207, 0.0, 0.003]);
            add(ts, "pillar_b", [0.1, 2.4, 0.1], [1.207, 0.0, 0.003]);
            add(ts, id, size, [x, y - drop_m, 0.02]);
        });
    }
}

// #145 Scope, review round 1: a sign (top at 2.0) on two separate rods 0.02 m thick, and on
// one rod beside its centre.
#[test]
fn sign_on_thin_rods_is_not_floating() {
    for (depth_m, rods) in [
        (0.05, &[("rod_a", -0.35, 0.0), ("rod_b", 0.35, 0.0)][..]),
        (0.4, &[("rod_a", -0.35, 0.03), ("rod_b", 0.35, 0.03)]),
        (0.4, &[("rod", 0.1, 0.05)]),
    ] {
        assert_hangs_only_in_contact("sign", 1.5, |ts, drop_m| {
            add_high_slab(ts);
            for &(id, x, z) in rods {
                add(ts, id, [0.02, 0.5, 0.02], [x, 2.0, z]);
            }
            add(ts, "sign", [1.0, 0.4, depth_m], [0.0, 1.6 - drop_m, 0.0]);
        });
    }
}

// #145 Scope, review round 1: the seat of a swing (top at 0.6) on two ropes.
#[test]
fn swing_seat_on_two_ropes_is_not_floating() {
    assert_hangs_only_in_contact("seat", 0.46, |ts, drop_m| {
        add_high_slab(ts);
        add(ts, "rope_a", [0.02, 1.9, 0.02], [-0.25, 0.6, 0.0]);
        add(ts, "rope_b", [0.02, 1.9, 0.02], [0.25, 0.6, 0.0]);
        add(ts, "seat", [0.6, 0.04, 0.25], [0.0, 0.56 - drop_m, 0.0]);
    });
}

// #145 Scope, review round 1: a ball lamp 0.3 m in diameter under a rod that meets its pole.
#[test]
fn ball_under_a_rod_is_not_floating() {
    assert_hangs_only_in_contact("ball", 1.6, |ts, drop_m| {
        add_high_slab(ts);
        add(ts, "rod", [0.02, 0.5, 0.02], [0.1, 2.0, 0.05]);
        add(ts, "ball", [0.3; 3], [0.1, 1.7 - drop_m, 0.05]);
        make_ball(ts, "ball", 0.3);
    });
}

// #145 Scope, review round 2: a sign on a rod 5 mm or 1 cm thick hangs wherever the scene
// stands: at the origin and around x = z = 30 and 50, where an f32 step of x · z is as large as
// a part of the rod's end. 0.10 m lower, the sign floats 1.5 m above the ground.
#[test]
fn sign_on_a_thin_rod_hangs_far_from_the_origin() {
    let mut silent = Vec::new();
    let mut false_alarms = Vec::new();
    for centre in [0.0_f32, 30.0, 50.0] {
        for rod_m in [0.005, 0.01] {
            for (dx, dz) in [
                (0.16, -0.11),
                (-0.33, 0.07),
                (0.05, 0.13),
                (0.21, 0.02),
                (-0.14, -0.06),
                (0.38, 0.1),
                (-0.07, 0.04),
                (0.29, -0.14),
            ] {
                for drop_m in [0.0, 0.1] {
                    let mut ts = empty_scene();
                    add(&mut ts, "slab", [3.0, 0.1, 2.0], [centre, 2.5, centre]);
                    for (id, x) in [("pillar_a", -1.2), ("pillar_b", 1.2)] {
                        add(&mut ts, id, [0.1, 2.5, 0.1], [centre + x, 0.0, centre]);
                    }
                    let rod_at = [centre + dx, 2.0, centre + dz];
                    add(&mut ts, "rod", [rod_m, 0.5, rod_m], rod_at);
                    let sign_at = [centre, 1.6 - drop_m, centre];
                    add(&mut ts, "sign", [1.0, 0.4, 0.4], sign_at);

                    let scene = format!("rod {rod_m} at {rod_at:?}");
                    let found = about(&ts, "sign");
                    if drop_m == 0.0 {
                        if !found.is_empty() {
                            false_alarms.push(scene);
                        }
                    } else if found.len() != 1
                        || found[0].code != FLOATING
                        || (found[0].details["gap_m"] - 1.5).abs() > 1e-4
                    {
                        silent.push(scene);
                    }
                }
            }
        }
    }
    assert!(silent.is_empty(), "0.10 m lower, not floating: {silent:#?}");
    assert!(
        false_alarms.is_empty(),
        "{} hanging signs are reported: {false_alarms:#?}",
        false_alarms.len()
    );
}

// #145 Scope, review round 2: a floating box whose top is level with a slab's underside, but
// which stands beside the slab: the two share an edge and no area, so the slab does not hold
// the box. World positions are f32 (steps of 4e-6 m at 50 m), so the shared edge may open or
// overlap by some of these steps.
#[test]
fn box_that_shares_only_an_edge_with_a_slab_floats() {
    let mut silent = Vec::new();
    for centre in [0.0_f32, 5.0, 20.0, 50.0] {
        for (step, yaw_deg) in [0.0_f32, 0.0, 0.0, 30.0, 45.0, 10.0, 70.0, 0.0]
            .into_iter()
            .enumerate()
        {
            let x = centre + f32::from(u8::try_from(step).expect("few steps")) * 0.113;
            let (sin, cos) = yaw_deg.to_radians().sin_cos();
            // Half the slab's length plus half the box.
            let beside = 1.5 + 0.2;
            let mut ts = empty_scene();
            for (id, size, at) in [
                ("slab", [3.0, 0.1, 2.0], [x, 2.5, centre]),
                ("pillar", [0.1, 2.5, 0.1], [x, 0.0, centre]),
                (
                    "box",
                    [0.4; 3],
                    [x + cos * beside, 2.1, centre - sin * beside],
                ),
            ] {
                ts.add_box(id, PRIMITIVE, size, at, yaw_deg);
            }
            let found = about(&ts, "box");
            if found.len() != 1
                || found[0].code != FLOATING
                || (found[0].details["gap_m"] - 2.1).abs() > 1e-4
            {
                silent.push(format!("slab at ({x}, {centre}), yaw {yaw_deg}: {found:?}"));
            }
        }
    }
    assert!(
        silent.is_empty(),
        "{} floating boxes are not reported: {silent:#?}",
        silent.len()
    );
}

// #145 clarification 1, review round 1: the arm is sunk 0.03 m into a tray that floats, so it
// is not held up and cannot hold the lamp under its free end.
#[test]
fn holder_sunk_into_a_floating_object_does_not_hold() {
    let mut ts = empty_scene();
    add(&mut ts, "tray", [1.0, 0.1, 1.0], [0.0, 1.0, 0.0]);
    add(&mut ts, "arm", [1.2, 0.1, 0.2], [0.6, 1.07, 0.0]);
    add(&mut ts, "lamp", [0.2, 0.3, 0.2], [1.0, 0.77, 0.0]);
    for (id, gap_m) in [("tray", 1.0), ("lamp", 0.77)] {
        assert_single(
            &about(&ts, id),
            FLOATING,
            &[id],
            gap_m,
            &format!(
                "set {id}'s position_m[1] to 0.00 so it stands on the ground; ignore this if {id} \
                 is mounted on a wall"
            ),
        );
    }
    assert_single(
        &about(&ts, "arm"),
        SUNK,
        &["arm", "tray"],
        0.03,
        "raise arm's position_m[1] to 1.10",
    );
}

// #145 clarification 1, review round 1: a board lies on one floating box (top at 0.8) and is
// sunk 0.05 m into another (top at 0.85). It holds neither of them up.
#[test]
fn board_sunk_into_one_of_two_floating_boxes_does_not_hold() {
    let mut ts = empty_scene();
    add(&mut ts, "low", [0.4, 0.5, 0.4], [0.0, 0.3, 0.0]);
    add(&mut ts, "high", [0.4, 0.6, 0.4], [0.8, 0.25, 0.0]);
    add(&mut ts, "board", [1.2, 0.1, 0.4], [0.4, 0.8, 0.0]);
    for (id, gap_m) in [("low", 0.3), ("high", 0.25)] {
        assert_single(
            &about(&ts, id),
            FLOATING,
            &[id],
            gap_m,
            &format!(
                "set {id}'s position_m[1] to 0.00 so it stands on the ground; ignore this if {id} \
                 is mounted on a wall"
            ),
        );
    }
    assert_single(
        &about(&ts, "board"),
        SUNK,
        &["board", "high"],
        0.05,
        "raise board's position_m[1] to 0.85",
    );
}

// #145 clarification 1, review round 1 (guard): a beam sunk 0.03 m into pillars that are held
// up themselves, on the implicit ground or on a platform, still holds the lamp under it.
#[test]
fn holder_sunk_into_a_held_object_holds() {
    for base_m in [0.0, 0.2] {
        let mut ts = empty_scene();
        if base_m > 0.0 {
            add(&mut ts, "platform", [3.0, base_m, 1.0], [0.0; 3]);
        }
        for (id, x) in [("pillar_a", -0.807), ("pillar_b", 0.807)] {
            add(&mut ts, id, [0.1, 1.0, 0.1], [x, base_m, 0.003]);
        }
        add(&mut ts, "beam", [2.0, 0.1, 0.1], [0.0, base_m + 0.97, 0.0]);
        add(&mut ts, "lamp", [0.2, 0.3, 0.2], [0.1, base_m + 0.67, 0.0]);
        assert_eq!(about(&ts, "lamp"), [], "pillars on {base_m}");
        let beam = about(&ts, "beam");
        assert_eq!(beam.len(), 1, "{beam:?}");
        assert_eq!(beam[0].code, SUNK, "fixture: the beam is sunk");
    }
}

// #145 AC3: a chair 0.3 m above the floor, its back at the north wall (z = −1.5).
#[test]
fn chair_floating_at_a_wall_is_reported_with_the_wall_hint() {
    let mut ts = empty_scene();
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0; 3]);
    add(&mut ts, "chair", [0.45, 0.9, 0.45], [0.5, 0.3, -1.275]);
    assert_single(
        &check(&ts),
        FLOATING,
        &["chair", "room"],
        0.3,
        "set chair's position_m[1] to 0.00 so it stands on room; ignore this if chair is \
         mounted on a wall",
    );
}

// #145 AC4: plates thinner than twice their depth, 0.03 m deep in the 0.05 m thick top of a
// table (0.75). At the height of the fix nothing is reported.
#[test]
fn thin_plate_in_a_table_top_is_sunk() {
    for thickness in [0.02, 0.03, 0.04] {
        let scene = |y: f32| {
            let mut ts = empty_scene();
            add_legged_table(&mut ts, CORNER_LEGS, [0.0; 3]);
            add(&mut ts, "plate", [0.3, thickness, 0.2], [0.1, y, 0.05]);
            ts
        };
        assert_single(
            &check(&scene(0.72)),
            SUNK,
            &["plate", "table"],
            0.03,
            "raise plate's position_m[1] to 0.75",
        );
        assert_eq!(
            check(&scene(0.75)),
            [],
            "{thickness} m thick, after the fix"
        );
    }
}

// #145 Scope: less than 0.25 m deep in a surface, also if that is many times the thickness:
// in a solid platform (top at 0.5), and in the floor of a room at y = 1.
#[test]
fn thin_plate_deep_in_a_surface_is_sunk() {
    for depth in [0.03_f32, 0.1, 0.24] {
        let mut ts = empty_scene();
        add(&mut ts, "platform", [2.0, 0.5, 2.0], [0.0; 3]);
        add(&mut ts, "plate", [0.3, 0.02, 0.2], [0.1, 0.5 - depth, 0.05]);
        assert_single(
            &check(&ts),
            SUNK,
            &["plate", "platform"],
            f64::from(depth),
            "raise plate's position_m[1] to 0.50",
        );
    }

    let mut ts = empty_scene();
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, 1.0, 0.0]);
    add(&mut ts, "plate", [0.3, 0.02, 0.2], [0.1, 0.97, 0.05]);
    assert_single(
        &check(&ts),
        SUNK,
        &["plate", "room"],
        0.03,
        "raise plate's position_m[1] to 1.00",
    );
}

// #145 AC5: a plate 0.02 m thick on the low board (top at 0.12) of a shelf whose next board
// (0.19 to 0.21) is 0.05 m above the plate: less than 0.25 m above the plate's bottom, but the
// plate is not in it.
#[test]
fn thin_plate_under_a_close_board_gives_no_diagnostics() {
    let mut ts = empty_scene();
    add_parts(
        &mut ts,
        "shelf",
        &[
            ([0.02, 1.0, 0.4], [-0.49, 0.0, 0.0]),
            ([0.02, 1.0, 0.4], [0.49, 0.0, 0.0]),
            ([0.96, 0.02, 0.4], [0.0, 0.1, 0.0]),
            ([0.96, 0.02, 0.4], [0.0, 0.19, 0.0]),
        ],
        [0.0; 3],
    );
    add(&mut ts, "plate", [0.25, 0.02, 0.2], [0.02, 0.12, 0.01]);
    assert_eq!(check(&ts), []);
}

// ---------------------------------------------------------------------------------------
// #145 review round 3: following the advice comes to rest on the support
// ---------------------------------------------------------------------------------------

/// The top of [`add_ridged_support`] and the top of its ridge. The step (0.06 m) is higher
/// than the start of the support rays of an item 0.05 m high (0.025 m) and lower than
/// `PROBE_HEIGHT_M`.
const SUPPORT_TOP_M: f32 = 0.50;
const RIDGE_TOP_M: f32 = 0.56;

/// Adds `"support"`, a 0.8 m square slab with its top at `SUPPORT_TOP_M`. A ridge 0.1 m wide
/// and `RIDGE_TOP_M` high runs across it, from `ridge[0]` to `ridge[1]` on the x axis (on the
/// z axis if `along_x`). One of these is (nearly) 0, so one vertical side of the ridge is under
/// the centre. Like the two lid flaps of a carton, the ridge and the top beside it are
/// separate faces that meet in plan view without sharing a vertex, and every face is a sheet
/// with two sides.
fn add_ridged_support(ts: &mut TestScene, ridge: [f32; 2], along_x: bool) {
    let (e, low, high, [l, r]) = (0.4, SUPPORT_TOP_M, RIDGE_TOP_M, ridge);
    let quads: [[[f32; 3]; 4]; 8] = [
        // Top: left of the ridge, the ridge, right of the ridge.
        [[-e, low, e], [l, low, e], [l, low, -e], [-e, low, -e]],
        [[l, high, e], [r, high, e], [r, high, -e], [l, high, -e]],
        [[r, low, e], [e, low, e], [e, low, -e], [r, low, -e]],
        // Sides of the ridge.
        [[l, low, -e], [l, low, e], [l, high, e], [l, high, -e]],
        [[r, low, e], [r, low, -e], [r, high, -e], [r, high, e]],
        // Underside and the two outer sides.
        [[-e, 0.0, -e], [e, 0.0, -e], [e, 0.0, e], [-e, 0.0, e]],
        [[-e, 0.0, -e], [-e, 0.0, e], [-e, low, e], [-e, low, -e]],
        [[e, 0.0, e], [e, 0.0, -e], [e, low, -e], [e, low, e]],
    ];
    let vertex = |[x, y, z]: [f32; 3]| if along_x { [z, y, x] } else { [x, y, z] };
    let vertices = quads
        .iter()
        .flatten()
        .map(|v| Vec3::from_array(vertex(*v)))
        .collect();
    // Both sides of every quad, so the winding does not depend on `along_x`.
    let indices = (0..8_u32)
        .flat_map(|q| [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|k| 4 * q + k))
        .collect();
    let mesh = Mesh::new(vertices, indices, GREY).expect("hand-written mesh");
    add(ts, "support", [1.0; 3], [0.0; 3]);
    let scene = ts.scene_mut();
    let part = scene.find_node("support/mesh").expect("the box part");
    let mesh = scene.add_mesh(mesh);
    scene.node_mut(part).mesh = Some(mesh);
}

/// The height in the fix of a ground-contact diagnostic.
fn fix_height(d: &Diagnostic) -> f32 {
    d.fix
        .split("position_m[1] to ")
        .nth(1)
        .and_then(|rest| rest.split([' ', ';']).next())
        .and_then(|y| y.parse().ok())
        .unwrap_or_else(|| panic!("the fix has a height: {d:?}"))
}

/// Follows the advice about `"item"` from `start`, at most 4 times. `Ok`: the height at
/// which nothing is reported; `Err`: the heights given by the fixes.
fn follow_advice(start: f32, scene: impl Fn(f32) -> TestScene) -> Result<f32, Vec<String>> {
    let (mut y, mut steps) = (start, Vec::new());
    for _ in 0..=4 {
        let found = about(&scene(y), "item");
        let Some(d) = found.first() else {
            return Ok(y);
        };
        y = fix_height(d);
        steps.push(format!("{} -> {y:.2}", d.code));
    }
    Err(steps)
}

/// Follows the advice about an item of `size_m` centred on [`add_ridged_support`], from above
/// the support, on the ridge, on the slab and 0.05 m deep in the slab. Adds a line to `wrong`
/// for every start from which it does not come to rest on the ridge or on the slab: both are
/// surfaces under the centre, so either is accepted.
fn follow_on_ridge(wrong: &mut Vec<String>, ridge: [f32; 2], along_x: bool, size_m: [f32; 3]) {
    for start in [1.0, RIDGE_TOP_M, SUPPORT_TOP_M, 0.45] {
        let end = follow_advice(start, |y| {
            let mut ts = empty_scene();
            add_ridged_support(&mut ts, ridge, along_x);
            add(&mut ts, "item", size_m, [0.0, y, 0.0]);
            ts
        });
        if !matches!(end, Ok(SUPPORT_TOP_M | RIDGE_TOP_M)) {
            let axis = if along_x { "z" } else { "x" };
            let height = size_m[1];
            wrong.push(format!(
                "ridge at {axis} = {ridge:?}, item {height} m high, from {start}: {end:?}"
            ));
        }
    }
}

// #145 review round 3 (B1): an item centred on a vertical step of its support. Its other
// samples (±0.12) are beside the ridge, so only the centre decides between 0.50 and 0.56. The
// step is tried on both sides and both axes, because a ray and a triangle test can differ on
// one side of a face and agree on the other.
#[test]
fn advice_settles_on_a_step_under_the_centre() {
    let mut wrong = Vec::new();
    for along_x in [false, true] {
        for ridge in [[-0.1, 0.0], [0.0, 0.1]] {
            follow_on_ridge(&mut wrong, ridge, along_x, [0.3, 0.05, 0.3]);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// #145 review round 3: the same when the side of the ridge is a few nanometres beside the
// centre, as in models whose coordinates carry f32 rounding (the window sill of
// `structure/interior_wall_window` ends at z = 7.5e-9). A long ray can miss a face so close to
// its edge while a short one hits it, so a surface that only a short ray confirms is not
// necessarily one that the support ray finds after the fix.
#[test]
fn advice_settles_on_a_step_within_rounding_of_the_centre() {
    let mut wrong = Vec::new();
    for along_x in [false, true] {
        for ridge in [[-0.1, 2e-9], [-2e-9, 0.1]] {
            for height in [0.05, 0.1] {
                follow_on_ridge(&mut wrong, ridge, along_x, [0.3, height, 0.3]);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// #145 Scope ("less than 0.25 m ... also if the object is thin"): a fix height has 2 decimals,
// so an item can end up to 0.005 m deep in its support. Here the top is at 0.504 and the fix
// says 0.50. For an item lower than 0.008 m the support rays (from half its height) then start
// inside the support, but it still stands on the top within the tolerance: not on the
// underside of the seat (0.40), from where the advice leads back to 0.50, or on the ground
// under the block.
#[test]
fn rounded_advice_for_a_flat_item_settles_on_the_top() {
    // A seat 0.104 m thick on a leg beside all samples, and a solid block.
    let seat = [
        ([0.5, 0.104, 0.5], [0.0, 0.4, 0.0]),
        ([0.04, 0.4, 0.04], [-0.2, 0.0, -0.2]),
    ];
    let block = [([0.5, 0.504, 0.5], [0.0; 3])];
    let mut wrong = Vec::new();
    for (name, parts) in [("seat", &seat[..]), ("block", &block[..])] {
        for height in [0.002, 0.006] {
            for start in [1.0, 0.5, 0.45] {
                let end = follow_advice(start, |y| {
                    let mut ts = empty_scene();
                    add_parts(&mut ts, "support", parts, [0.0; 3]);
                    add(&mut ts, "item", [0.2, height, 0.02], [0.03, y, 0.01]);
                    ts
                });
                if !matches!(end, Ok(0.5)) {
                    wrong.push(format!("{height} m on the {name}, from {start}: {end:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// #145 Scope, review round 4: a support with two layers, like a table top above its frame. The
// lower layer is 0.36 to 0.40, the upper one 0.42 to 0.46, on legs beside all samples. An item
// 0.16 m high with its bottom at 0.23 to 0.27 has its top at 0.39 to 0.43: it is in the lower
// layer, but not in the upper one by more than the tolerance. It is told to rise to 0.40 first.
// There its support rays start at 0.48, above the upper layer, so the next fix is 0.46, where
// nothing is reported. The upper layer must not hide the lower one: without the lower one the
// item floats above the ground (from 0.23), or it hangs from the upper layer, which its top
// touches, and nothing is reported (from 0.25 and 0.27).
#[test]
fn item_below_two_layers_is_told_to_rise() {
    let parts = [
        ([0.8, 0.04, 0.8], [0.0, 0.36, 0.0]),
        ([0.8, 0.04, 0.8], [0.0, 0.42, 0.0]),
        ([0.04, 0.42, 0.04], [-0.38, 0.0, -0.38]),
        ([0.04, 0.42, 0.04], [0.38, 0.0, 0.38]),
    ];
    let found = |y: f32| {
        let mut ts = empty_scene();
        add_parts(&mut ts, "support", &parts, [0.0; 3]);
        add(&mut ts, "item", [0.2, 0.16, 0.2], [0.03, y, 0.02]);
        about(&ts, "item")
    };
    for start in [0.23_f32, 0.25, 0.27] {
        for (y, top, fix) in [(start, 0.40, "0.40"), (0.40, 0.46, "0.46")] {
            assert_single(
                &found(y),
                SUNK,
                &["item", "support"],
                f64::from(top - y),
                &format!("raise item's position_m[1] to {fix}"),
            );
        }
    }
    assert_eq!(found(0.46), []);
}

// ---------------------------------------------------------------------------------------
// AC8: registry and report
// ---------------------------------------------------------------------------------------

// AC8: `default_validators()` contains the ground-contact validator exactly once.
#[test]
fn ground_contact_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "ground_contact").count(),
        1,
        "registered validators: {names:?}"
    );
}

// Scope / AC8: the name is `"ground_contact"` and `codes()` lists exactly the two codes.
#[test]
fn name_and_codes() {
    assert_eq!(GroundContact.name(), "ground_contact");
    let mut codes = GroundContact.codes().to_vec();
    codes.sort_unstable();
    assert_eq!(codes, [FLOATING, SUNK]);
}

// Scope: every object is checked, and reports do not depend on the insertion order.
#[test]
fn every_object_is_reported_in_the_same_order() {
    let report = |boxes: [(&str, f32, f32); 3]| {
        let mut ts = empty_scene();
        for (id, x, y) in boxes {
            add(&mut ts, id, [0.5; 3], [x, y, 0.0]);
        }
        let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
        let validators: Vec<Box<dyn Validator>> = vec![Box::new(GroundContact)];
        run_validators(&ctx, &validators)
    };
    let (a, b, c) = (("a", -2.0, 0.3), ("b", 0.0, -0.1), ("c", 2.0, 0.5));
    let first = report([a, b, c]);
    let found: Vec<(&str, &str)> = first
        .diagnostics()
        .iter()
        .map(|d| (d.code, d.objects[0].as_str()))
        .collect();
    assert_eq!(found, [(FLOATING, "a"), (FLOATING, "c"), (SUNK, "b")]);
    assert_eq!(first, report([c, b, a]));
}

// Scope: the diagnostics cover the context's time range.
#[test]
fn time_range_comes_from_the_context() {
    let range = TimeRange {
        from_s: 0.5,
        to_s: 1.5,
    };
    for y in [0.3, -0.1] {
        let ts = box_at(y);
        let mut input = ts.input(&[]);
        input.time_range = range;
        let found = check_input(input);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].time_range, range);
    }
}
