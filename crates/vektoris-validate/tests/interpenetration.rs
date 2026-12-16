//! Interpenetration validator (issue #30 with its amendment, AC1–AC8 at crate level).
//!
//! All expected values are hand-computed from box sizes and ground points. An object is one
//! solid made of all its parts. For every world axis and sense, the depth is the shift that
//! separates the two solids along it; `depth_m` is the smallest of these shifts. Two boxes
//! overlapping by 0.2 m along X and fully along Y and Z therefore have depth 0.2.
//!
//! The shot-level cases are `tests/validators/cases/interpenetration_*`; scenes with catalog
//! models are in `crates/vektoris/tests/interpenetration.rs`.

mod common;

use common::TestScene;
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_scene::{NodeId, Primitive, RoomOptions, primitive_mesh, room};
use vektoris_validate::interpenetration::{ERROR_DEPTH_M, TOLERANCE_M};
use vektoris_validate::{
    CatalogInfo, Diagnostic, Interpenetration, ObjectKind, Report, Severity, TimeRange,
    ValidationContext, ValidationInput, Validator, default_validators, run_validators,
};

const CODE: &str = "OBJECTS_INTERPENETRATE";
const PRIMITIVE: ObjectKind = ObjectKind::Primitive;
const UNIT: [f32; 3] = [1.0; 3];
const ORIGIN: [f32; 3] = [0.0; 3];

const GREY: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.5,
    b: 0.5,
};

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// Runs the interpenetration validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    Interpenetration.check(&ctx, &mut out);
    out
}

/// Runs the interpenetration validator on `ts`.
fn check(ts: &TestScene) -> Vec<Diagnostic> {
    check_input(ts.input(&[]))
}

fn empty_scene() -> TestScene {
    TestScene::new([0.0, 1.5, 5.0], [0.0, 0.5, 0.0])
}

fn add(ts: &mut TestScene, id: &str, size_m: [f32; 3], ground_point_m: [f32; 3]) -> NodeId {
    ts.add_box(id, PRIMITIVE, size_m, ground_point_m, 0.0)
}

/// Boxes `"a"` (unit, at the origin) and `"b"`.
fn two_boxes(b_size: [f32; 3], b_at: [f32; 3]) -> TestScene {
    let mut ts = empty_scene();
    add(&mut ts, "a", UNIT, ORIGIN);
    add(&mut ts, "b", b_size, b_at);
    ts
}

fn mesh(kind: Primitive, size_m: [f32; 3]) -> Mesh {
    primitive_mesh(kind, Vec3::from_array(size_m), GREY).expect("valid size")
}

/// Adds an object at `ground_point_m` with one child `"{id}/{name}"` per part, each at its
/// offset. (The placeholder box of the helper is hidden.)
fn add_parts(
    ts: &mut TestScene,
    id: &str,
    kind: ObjectKind,
    parts: Vec<(&str, Mesh, [f32; 3])>,
    ground_point_m: [f32; 3],
) {
    let group = ts.add_box(id, kind, UNIT, ground_point_m, 0.0);
    let scene = ts.scene_mut();
    let placeholder = scene.find_node(&format!("{id}/mesh")).expect("box part");
    scene.node_mut(placeholder).visible = false;
    for (name, mesh, at) in parts {
        let mesh = scene.add_mesh(mesh);
        scene
            .add_node(
                format!("{id}/{name}"),
                Some(group),
                Transform::from_translation(Vec3::from_array(at)),
                Some(mesh),
            )
            .expect("part under its group");
    }
}

/// The triangles of a box of `size_m` (ground point at the origin) for which `keep` accepts
/// `(outward normal, index of the triangle among those with this normal)`.
fn partial_box(size_m: [f32; 3], keep: impl Fn(Vec3, usize) -> bool) -> Mesh {
    let full = mesh(Primitive::Box, size_m);
    let mut seen: Vec<Vec3> = Vec::new();
    let mut indices = Vec::new();
    for tri in full.indices().as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| full.positions()[i as usize]);
        let normal = (b - a).cross(c - a).normalize().round();
        let nth = seen.iter().filter(|n| **n == normal).count();
        seen.push(normal);
        if keep(normal, nth) {
            indices.extend_from_slice(tri);
        }
    }
    assert_eq!(seen.len(), 12, "fixture: a box has 12 triangles");
    Mesh::new(full.positions().to_vec(), indices, GREY).expect("partial box")
}

/// Asserts that `found` is exactly one `OBJECTS_INTERPENETRATE` about `objects`, over the
/// whole time range, with only `depth_m` = `depth_m` (± 0.01), a message that names both
/// `parts` and the depth, and a fix that names one move of at least that depth. (The `fix_*`
/// tests check which object moves, the direction and the distance.)
fn assert_overlap(
    found: &[Diagnostic],
    severity: Severity,
    objects: [&str; 2],
    parts: [&str; 2],
    depth_m: f64,
) {
    assert_eq!(found.len(), 1, "expected exactly one {CODE}, got {found:?}");
    let d = &found[0];
    assert_eq!(d.code, CODE, "{d:?}");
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
    assert_eq!(d.details.keys().copied().collect::<Vec<_>>(), ["depth_m"]);
    assert!(
        (d.details["depth_m"] - depth_m).abs() <= 0.01,
        "expected depth_m {depth_m} ± 0.01: {d:?}"
    );
    for part in parts {
        assert!(
            d.message.contains(part),
            "the message names {part}: {:?}",
            d.message
        );
    }
    let depth = format!("{:.2} m", d.details["depth_m"]);
    assert!(
        d.message.contains(&depth),
        "the message gives {depth}: {:?}",
        d.message
    );
    let (id, distance_m) = fix_move(&d.fix);
    assert!(objects.contains(&id), "the fix moves one of the two: {d:?}");
    assert_ne!(id, "room", "a room is never moved: {d:?}");
    assert!(
        distance_m >= rounded_up(d.details["depth_m"]) - 1e-9,
        "no direction needs less than the depth: {d:?}"
    );
}

/// `depth_m` rounded up to 0.01 m; an excess of up to 0.0001 m is ignored.
fn rounded_up(depth_m: f64) -> f64 {
    ((depth_m - 0.0001) * 100.0).ceil() / 100.0
}

/// The ID and the distance of a fix, which must name exactly one move:
/// `move <id> by <sign><distance> m along <axis>`.
fn fix_move(fix: &str) -> (&str, f64) {
    let words: Vec<&str> = fix.split(' ').collect();
    let ["move", id, "by", step, "m", "along", "X" | "Y" | "Z"] = words[..] else {
        panic!("not one move: {fix:?}");
    };
    let distance = step.strip_prefix(['+', '-']).expect("a sign");
    assert_eq!(
        distance.split('.').nth(1).map(str::len),
        Some(2),
        "two decimals: {fix:?}"
    );
    (id, distance.parse().expect("a distance"))
}

/// [`assert_overlap`] for boxes `"a"` and `"b"`.
fn assert_ab(ts: &TestScene, severity: Severity, depth_m: f64) {
    assert_overlap(
        &check(ts),
        severity,
        ["a", "b"],
        ["a/mesh", "b/mesh"],
        depth_m,
    );
}

// ---------------------------------------------------------------------------------------
// AC1: separate or touching
// ---------------------------------------------------------------------------------------

// AC1: 1 m apart, faces touching, 0.015 m apart; also touching along Z and at an edge.
#[test]
fn separate_and_touching_boxes_give_no_diagnostics() {
    for at in [
        [2.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.015, 0.0, 0.0],
        [0.3, 0.0, 1.0],
        [-1.0, 0.0, 1.0],
    ] {
        assert_eq!(check(&two_boxes(UNIT, at)), [], "b at {at:?}");
    }
}

// AC1 / Scope: `TOLERANCE_M` = 0.02: an overlap of 0.015 m is accepted, 0.025 m is not.
#[test]
fn tolerance_is_two_centimetres() {
    assert_eq!(TOLERANCE_M, 0.02);
    assert_eq!(check(&two_boxes(UNIT, [0.985, 0.0, 0.0])), []);
    assert_ab(
        &two_boxes(UNIT, [0.975, 0.0, 0.0]),
        Severity::Warning,
        0.025,
    );
}

// AC1 / Scope: touching faces of boxes turned by 30°: the world-space vertices carry rounding.
#[test]
fn touching_turned_boxes_give_no_diagnostics() {
    let (sin, cos) = 30.0_f32.to_radians().sin_cos();
    let mut ts = empty_scene();
    ts.add_box("a", PRIMITIVE, UNIT, ORIGIN, 30.0);
    ts.add_box("b", PRIMITIVE, UNIT, [cos, 0.0, -sin], 30.0);
    assert_eq!(check(&ts), []);
}

// ---------------------------------------------------------------------------------------
// AC2: overlap
// ---------------------------------------------------------------------------------------

// AC2: 0.2 m along X, whatever the side.
#[test]
fn overlapping_boxes_are_reported() {
    for at in [[0.8, 0.0, 0.0], [-0.8, 0.0, 0.0], [0.0, 0.0, 0.8]] {
        assert_ab(&two_boxes(UNIT, at), Severity::Error, 0.2);
    }
}

// AC2 / Scope: the smallest of the shifts counts: 0.2 along X, 0.7 along Y, 0.8 along Z.
#[test]
fn depth_is_the_smallest_separating_shift() {
    assert_ab(&two_boxes(UNIT, [0.8, 0.3, 0.2]), Severity::Error, 0.2);
}

// Amendment: equal boxes at the same position, where all faces are coplanar: the shortest way
// out is the whole depth of the box, 0.6 m along Z.
#[test]
fn equal_boxes_at_the_same_position_are_reported() {
    let mut ts = empty_scene();
    for id in ["a", "b"] {
        add(&mut ts, id, [1.0, 0.8, 0.6], ORIGIN);
    }
    assert_ab(&ts, Severity::Error, 0.6);
}

// Amendment: two crossing plates 0.05 m thick (no vertex of one is inside the other): along X
// or Z the shift is 0.5 + 0.025, along Y 1.
#[test]
fn crossing_plates_are_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "a", [1.0, 1.0, 0.05], ORIGIN);
    add(&mut ts, "b", [0.05, 1.0, 1.0], ORIGIN);
    assert_ab(&ts, Severity::Error, 0.525);
}

// Amendment (known limit): depth is measured along the world axes: boxes turned by 30° that
// overlap by 0.2 m along their own axis need a shift of 0.2 / cos 30° = 0.231 m along X.
#[test]
fn depth_of_turned_boxes_is_measured_along_the_world_axes() {
    let (sin, cos) = 30.0_f32.to_radians().sin_cos();
    let mut ts = empty_scene();
    ts.add_box("a", PRIMITIVE, UNIT, ORIGIN, 30.0);
    ts.add_box("b", PRIMITIVE, UNIT, [0.8 * cos, 0.0, -0.8 * sin], 30.0);
    assert_ab(&ts, Severity::Error, 0.2309);
}

// ---------------------------------------------------------------------------------------
// AC3: containment
// ---------------------------------------------------------------------------------------

// AC3: entirely inside `a` without touching its surface: the shortest way out is 0.6 m, along
// any axis (x: 0.5 + 0.1; y: 0.6 − 0; issue: at least 0.3).
#[test]
fn contained_box_is_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "a", UNIT, ORIGIN);
    add(&mut ts, "small", [0.2; 3], [0.0, 0.4, 0.0]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["a", "small"],
        ["a/mesh", "small/mesh"],
        0.6,
    );
}

// ---------------------------------------------------------------------------------------
// AC4: stacking and a turned box
// ---------------------------------------------------------------------------------------

// AC4: `b` stands on `a`.
#[test]
fn stacked_boxes_give_no_diagnostics() {
    assert_eq!(check(&two_boxes(UNIT, [0.0, 1.0, 0.0])), []);
    assert_eq!(check(&two_boxes([0.4; 3], [0.2, 1.0, 0.1])), []);
}

// AC4: the corner of the turned box is at x = 0.9 − √0.5 = 0.193, 0.307 m inside `a`.
#[test]
fn corner_of_a_turned_box_is_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "a", UNIT, ORIGIN);
    ts.add_box("b", PRIMITIVE, UNIT, [0.9, 0.0, 0.0], 45.0);
    assert_ab(&ts, Severity::Error, 0.307);
}

// ---------------------------------------------------------------------------------------
// AC5: rooms
// ---------------------------------------------------------------------------------------

// AC5: the box (z ∈ [−1.9, −0.9]) goes through the north wall (z ∈ [−1.6, −1.5]): 0.4 m back
// into the room.
#[test]
fn box_through_a_wall_is_reported() {
    let mut ts = empty_scene();
    ts.add_room("room", [4.0, 2.5, 3.0], ORIGIN);
    add(&mut ts, "box", UNIT, [0.0, 0.0, -1.4]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["box", "room"],
        ["box/mesh", "room/wall_north"],
        0.4,
    );
}

// AC5: on the floor, against the north wall, and 0.2 m deep in the excluded floor.
#[test]
fn box_on_or_in_the_room_floor_gives_no_diagnostics() {
    for at in [ORIGIN, [0.0, 0.0, -1.0], [0.0, -0.2, 0.0]] {
        let mut ts = empty_scene();
        ts.add_room("room", [4.0, 2.5, 3.0], ORIGIN);
        add(&mut ts, "box", UNIT, at);
        assert_eq!(check(&ts), [], "box at {at:?}");
    }
}

// Scope: ceilings take part: the box (y ∈ [2.2, 3.2]) is 0.4 m below the top of the ceiling
// slab (y ∈ [2.5, 2.6]).
#[test]
fn box_through_the_ceiling_is_reported() {
    let options = RoomOptions {
        ceiling: true,
        ..RoomOptions::default()
    };
    let parts = room(Vec3::new(4.0, 2.5, 3.0), &[], &options).expect("room");
    let parts = parts
        .iter()
        .map(|(name, mesh)| (name.as_str(), mesh.clone(), ORIGIN))
        .collect();
    let mut ts = empty_scene();
    add_parts(&mut ts, "room", ObjectKind::Room, parts, ORIGIN);
    add(&mut ts, "box", UNIT, [0.0, 2.2, 0.0]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["box", "room"],
        ["box/mesh", "room/ceiling"],
        0.4,
    );
}

// Scope: only the floor of a room is left out: a part `"tub/floor"` of a prop counts.
#[test]
fn floor_part_of_a_prop_is_checked() {
    let mut ts = empty_scene();
    let floor = mesh(Primitive::Box, UNIT);
    add_parts(
        &mut ts,
        "tub",
        ObjectKind::Prop,
        vec![("floor", floor, ORIGIN)],
        ORIGIN,
    );
    add(&mut ts, "box", UNIT, [0.8, 0.0, 0.0]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["box", "tub"],
        ["box/mesh", "tub/floor"],
        0.2,
    );
}

// ---------------------------------------------------------------------------------------
// AC6: grounds
// ---------------------------------------------------------------------------------------

// AC6: sunk 0.2 m into a ground object; and a solid object of kind `Ground`, whichever of the
// two IDs is smaller.
#[test]
fn grounds_are_not_checked() {
    let mut ts = empty_scene();
    ts.add_ground("ground", [20.0, 20.0]);
    add(&mut ts, "box", UNIT, [0.0, -0.2, 0.0]);
    assert_eq!(check(&ts), []);

    for id in ["a_ground", "z_ground"] {
        let mut ts = empty_scene();
        ts.add_box(id, ObjectKind::Ground, UNIT, ORIGIN, 0.0);
        add(&mut ts, "box", UNIT, [0.7, 0.0, 0.0]);
        assert_eq!(check(&ts), [], "{id}");
    }
}

// Scope: all other kinds are checked against each other.
#[test]
fn props_characters_and_primitives_are_checked() {
    let kinds = [
        ObjectKind::Prop,
        ObjectKind::Character,
        ObjectKind::Primitive,
    ];
    for kind_a in kinds {
        for kind_b in kinds {
            let mut ts = empty_scene();
            ts.add_box("a", kind_a, UNIT, ORIGIN, 0.0);
            ts.add_box("b", kind_b, UNIT, [0.7, 0.0, 0.0], 0.0);
            assert_ab(&ts, Severity::Error, 0.3);
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC7: severity, order and determinism
// ---------------------------------------------------------------------------------------

// AC7: a warning below `ERROR_DEPTH_M` = 0.10 m, an error above it.
#[test]
fn severity_depends_on_the_depth() {
    assert_eq!(ERROR_DEPTH_M, 0.10);
    assert_ab(&two_boxes(UNIT, [0.95, 0.0, 0.0]), Severity::Warning, 0.05);
    assert_ab(&two_boxes(UNIT, [0.7, 0.0, 0.0]), Severity::Error, 0.3);
}

// AC7 / Scope: one diagnostic per pair, objects in ID order, the same report whatever the
// insertion order and on every run. `c` overlaps `a` by 0.3 and `b` by 0.05; `a` and `b` are
// 0.65 m apart; `d` is alone.
#[test]
fn every_pair_is_reported_once_and_deterministically() {
    let report = |order: [usize; 4]| -> Report {
        let boxes = [("a", -0.7), ("b", 0.95), ("c", 0.0), ("d", 5.0)];
        let mut ts = empty_scene();
        for i in order {
            add(&mut ts, boxes[i].0, UNIT, [boxes[i].1, 0.0, 0.0]);
        }
        let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
        let validators: Vec<Box<dyn Validator>> = vec![Box::new(Interpenetration)];
        let first = run_validators(&ctx, &validators);
        assert_eq!(first, run_validators(&ctx, &validators), "second run");
        first
    };
    let first = report([0, 1, 2, 3]);
    let found: Vec<(Severity, Vec<&str>)> = first
        .diagnostics()
        .iter()
        .map(|d| {
            (
                d.severity,
                d.objects.iter().map(String::as_str).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (Severity::Error, vec!["a", "c"]),
            (Severity::Warning, vec!["b", "c"])
        ]
    );
    assert_eq!(first, report([3, 2, 1, 0]));
}

// Scope: the diagnostics cover the context's time range.
#[test]
fn time_range_comes_from_the_context() {
    let range = TimeRange {
        from_s: 0.5,
        to_s: 1.5,
    };
    let ts = two_boxes(UNIT, [0.7, 0.0, 0.0]);
    let mut input = ts.input(&[]);
    input.time_range = range;
    let found = check_input(input);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].time_range, range);
}

// ---------------------------------------------------------------------------------------
// Amendment: an object is one solid
// ---------------------------------------------------------------------------------------

/// Unit box `"a"` split into two open parts: three faces each.
fn split_box_parts() -> Vec<(&'static str, Mesh, [f32; 3])> {
    let positive = partial_box(UNIT, |n, _| n.element_sum() > 0.0);
    let negative = partial_box(UNIT, |n, _| n.element_sum() < 0.0);
    vec![
        ("positive", positive, ORIGIN),
        ("negative", negative, ORIGIN),
    ]
}

// Amendment: two open parts that close only together, like catalog models split by colour.
// Overlap of 0.2 m along X, and a box inside that touches nothing.
#[test]
fn open_parts_that_close_together_are_one_solid() {
    let scene = |size: [f32; 3], at: [f32; 3]| {
        let mut ts = empty_scene();
        add_parts(&mut ts, "a", ObjectKind::Prop, split_box_parts(), ORIGIN);
        add(&mut ts, "b", size, at);
        ts
    };
    let ts = scene(UNIT, [0.8, 0.0, 0.0]);
    let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
    let parts = &ctx.world().object("a").expect("object").parts;
    assert_eq!(parts.len(), 2, "fixture");
    assert!(parts.iter().all(|p| p.has_shape() && !p.is_closed()));
    // Along X, `a` starts at its −X face and `b` at its own.
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["a", "b"],
        ["a/negative", "b/mesh"],
        0.2,
    );

    let found = check(&scene([0.2; 3], [0.0, 0.4, 0.0]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        (found[0].details["depth_m"] - 0.6).abs() <= 0.01,
        "{found:?}"
    );
}

// Scope: overlapping sub-meshes of one object are not compared with each other, and count as
// one solid: x ∈ [−0.5, 0.1] and [−0.1, 0.5] together are 1 m wide, so the way out of an equal
// unit box is 1 m. (Taken one by one they would give 0.6.)
#[test]
fn overlapping_parts_of_one_object_are_merged() {
    let half = || mesh(Primitive::Box, [0.6, 1.0, 1.0]);
    let parts = vec![
        ("left", half(), [-0.2, 0.0, 0.0]),
        ("right", half(), [0.2, 0.0, 0.0]),
    ];
    let mut ts = empty_scene();
    add_parts(&mut ts, "a", ObjectKind::Prop, parts, ORIGIN);
    assert_eq!(check(&ts), [], "one object alone");
    add(&mut ts, "b", UNIT, ORIGIN);
    let found = check(&ts);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        (found[0].details["depth_m"] - 1.0).abs() <= 0.01,
        "{found:?}"
    );
}

// Amendment: the message names the parts that overlap: `b` (x ∈ [0.6, 1.1]) is 0.15 m inside
// the right block (x ∈ [0.25, 0.75]) and far from the left one.
#[test]
fn message_names_the_overlapping_parts() {
    let block = || mesh(Primitive::Box, [0.5; 3]);
    let parts = vec![
        ("left", block(), [-0.5, 0.0, 0.0]),
        ("right", block(), [0.5, 0.0, 0.0]),
    ];
    let mut ts = empty_scene();
    add_parts(&mut ts, "a", ObjectKind::Prop, parts, ORIGIN);
    add(&mut ts, "b", [0.5; 3], [0.85, 0.0, 0.0]);
    let found = check(&ts);
    assert_overlap(
        &found,
        Severity::Error,
        ["a", "b"],
        ["a/right", "b/mesh"],
        0.15,
    );
    assert!(!found[0].message.contains("a/left"), "{found:?}");
}

/// `a` is the unit box without the faces that `keep` rejects; `b` is a whole box.
fn partial_a(
    size_m: [f32; 3],
    keep: impl Fn(Vec3, usize) -> bool,
    b_size: [f32; 3],
    b_at: [f32; 3],
) -> TestScene {
    let mut ts = empty_scene();
    let mesh = partial_box(size_m, keep);
    add_parts(
        &mut ts,
        "a",
        ObjectKind::Prop,
        vec![("shell", mesh, ORIGIN)],
        ORIGIN,
    );
    add(&mut ts, "b", b_size, b_at);
    ts
}

/// Asserts one diagnostic of `depth_m` between the shell `a` and the box `b`.
fn assert_shell(ts: &TestScene, depth_m: f64) {
    assert_overlap(
        &check(ts),
        Severity::Error,
        ["a", "b"],
        ["a/shell", "b/mesh"],
        depth_m,
    );
}

// Second amendment: `b` (x ∈ [0, 1], y ∈ [0.85, 1.85]) is 0.15 m deep in the top of `a`.
// Without the bottom face of `a`, or with one triangle of it missing, vertical lines leave `a`
// without having entered it. From the sample point upwards they still find its top, so the
// depth stays 0.15 and not the 0.5 m along X.
#[test]
fn unreliable_axis_still_gives_its_depth() {
    let at = [0.5, 0.85, 0.0];
    assert_shell(&partial_a(UNIT, |_, _| true, UNIT, at), 0.15);
    assert_shell(&partial_a(UNIT, |n, _| n != -Vec3::Y, UNIT, at), 0.15);
    for missing in [0, 1] {
        let keep = |n: Vec3, nth: usize| n != -Vec3::Y || nth != missing;
        assert_shell(&partial_a(UNIT, keep, UNIT, at), 0.15);
    }
}

// Second amendment: an open span ends at the bounds of the object. `a` has no bottom face and
// stands 0.15 m deep in `b` (y ∈ [−0.85, 0.15]): its lower end is y = 0.
#[test]
fn open_span_ends_at_the_bounds_of_the_object() {
    let keep = |n: Vec3, _: usize| n != -Vec3::Y;
    let ts = partial_a(UNIT, keep, UNIT, [0.5, -0.85, 0.0]);
    assert_shell(&ts, 0.15);
    assert_eq!(check(&ts)[0].fix, "move a by +0.15 m along Y");
}

// Second amendment: one triangle is missing from three faces, so every axis has unreliable
// lines (and reliable ones beside them). Open spans end at the bounds: equal boxes, 0.6 m
// along Z.
#[test]
fn unreliable_lines_on_every_axis_still_give_the_depth() {
    let size = [1.0, 0.8, 0.6];
    let keep = |n: Vec3, nth: usize| n.element_sum() > 0.0 || nth == 1;
    assert_shell(&partial_a(size, keep, size, ORIGIN), 0.6);
}

// Second amendment: a platform 4 m wide with one open place in its bottom. A box 0.01 m deep in
// its top only touches it; 0.05 m deep is a warning of that depth, not of the way to the side.
#[test]
fn one_open_place_does_not_change_a_shallow_contact() {
    let keep = |n: Vec3, nth: usize| n != -Vec3::Y || nth != 0;
    let scene = |depth_m: f32| {
        let at = [0.3, 0.5 - depth_m, 0.2];
        partial_a([4.0, 0.5, 4.0], keep, [0.6; 3], at)
    };
    assert_eq!(check(&scene(0.01)), []);
    assert_overlap(
        &check(&scene(0.05)),
        Severity::Warning,
        ["a", "b"],
        ["a/shell", "b/mesh"],
        0.05,
    );
}

// Second amendment: crossings within 1e-5 m are one group, entering first. `a` is a unit box in
// a double sheet (1.2 m wide) whose outward side lies 2e-6 m inside its inward side. Taken
// strictly in order, every line would leave the sheet before entering it. The sheet has no
// inside, so only the unit box counts: 0.2 m.
#[test]
fn coincident_faces_apart_by_rounding_are_one_crossing() {
    const GAP_M: f32 = 2e-6;
    let outward = mesh(Primitive::Box, [1.2; 3]);
    let larger = mesh(Primitive::Box, [1.2 + 2.0 * GAP_M; 3]);
    let mut indices = larger.indices().to_vec();
    for tri in indices.as_chunks_mut::<3>().0 {
        tri.swap(1, 2);
    }
    let inward = Mesh::new(larger.positions().to_vec(), indices, GREY).expect("inward side");
    let parts = vec![
        ("core", mesh(Primitive::Box, UNIT), ORIGIN),
        ("outward", outward, [0.0, -0.1, 0.0]),
        ("inward", inward, [0.0, -0.1 - GAP_M, 0.0]),
    ];
    let mut ts = empty_scene();
    add_parts(&mut ts, "a", ObjectKind::Prop, parts, ORIGIN);
    add(&mut ts, "b", UNIT, [0.8, 0.0, 0.0]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["a", "b"],
        ["a/core", "b/mesh"],
        0.2,
    );
}

// Third amendment: a group of close crossings on both sides of a sample point counts as one
// group. `a` is a unit box with a double sheet in it, 6e-6 m thick, inward side out (leaving at
// x − 3e-6, entering at x + 3e-6), and one more face at x = 1.5 that makes the line along X
// unreliable. Taken apart, the entering side alone would raise the count and the span would end
// at 1.5 instead of 0.5. The sheet is at one of the 16 sample lines of the overlap
// (x ∈ [0.3, 1.3]); `b` starts at 0.3, so the depth is 0.2.
#[test]
fn close_crossings_around_a_sample_point_are_one_group() {
    const HALF_M: f32 = 3e-6;
    // Two offsets: x is the first or the second coordinate of the grid.
    for offset in [0.4871, 0.5093] {
        let x = 0.3 + (1.0 + offset) / 16.0;
        let sheet = partial_box([2.0 * HALF_M, 1.0, 1.0], |n, _| n.x != 0.0);
        let mut indices = sheet.indices().to_vec();
        for tri in indices.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
        let sheet = Mesh::new(sheet.positions().to_vec(), indices, GREY).expect("sheet");
        let parts = vec![
            ("core", mesh(Primitive::Box, UNIT), ORIGIN),
            ("sheet", sheet, [x, 0.0, 0.0]),
            ("face", partial_box(UNIT, |n, _| n.x > 0.0), [1.0, 0.0, 0.0]),
        ];
        let mut ts = empty_scene();
        add_parts(&mut ts, "a", ObjectKind::Prop, parts, ORIGIN);
        add(&mut ts, "b", UNIT, [0.8, 0.0, 0.0]);
        assert_overlap(
            &check(&ts),
            Severity::Error,
            ["a", "b"],
            ["a/core", "b/mesh"],
            0.2,
        );
    }
}

// Amendment: a square tube without top and bottom. Vertical lines at the sample points meet
// no surface of `a`, so no span contains the point and Y has no shift; it does not count as 0.
#[test]
fn direction_without_spans_does_not_count_as_zero() {
    let keep = |n: Vec3, _: usize| n.y == 0.0;
    assert_shell(&partial_a(UNIT, keep, UNIT, [0.8, 0.0, 0.0]), 0.2);
}

// Amendment: 16 × 16 sample lines per axis: a post 0.08 m thick always meets one in a region
// 1.2 m wide (spacing 0.075 m). Table `b`, a wide top on one post, stands through the slab `a`
// (y ∈ [0.5, 0.6]): the post (x ∈ [0.26, 0.34]) leaves the slab (x up to 0.6) after 0.34 m.
#[test]
fn thin_post_through_a_wide_slab_is_reported() {
    let mut ts = empty_scene();
    add(&mut ts, "a", [1.2, 0.1, 1.2], [0.0, 0.5, 0.0]);
    let post = mesh(Primitive::Box, [0.08, 1.2, 0.08]);
    let top = mesh(Primitive::Box, [1.2, 0.1, 1.2]);
    let parts = vec![
        ("post", post, [0.3, 0.0, -0.3]),
        ("top", top, [0.0, 1.2, 0.0]),
    ];
    add_parts(&mut ts, "b", ObjectKind::Prop, parts, ORIGIN);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["a", "b"],
        ["a/mesh", "b/post"],
        0.34,
    );
}

// Amendment (known limit): a single sheet has no inside: a plane through a box.
#[test]
fn single_sheet_gives_no_diagnostics() {
    let mut ts = empty_scene();
    add(&mut ts, "box", UNIT, ORIGIN);
    let sheet = mesh(Primitive::Plane, [2.0, 0.0, 2.0]);
    let parts = vec![("sheet", sheet, ORIGIN)];
    add_parts(&mut ts, "cloth", ObjectKind::Prop, parts, [0.0, 0.5, 0.0]);
    assert_eq!(check(&ts), []);
}

// Third amendment: the fix names one safe move
// ---------------------------------------------------------------------------------------

/// The fix of the only diagnostic in `found`.
fn the_fix(found: &[Diagnostic]) -> &str {
    assert_eq!(found.len(), 1, "{found:?}");
    &found[0].fix
}

/// The fix of the only diagnostic of `ts`.
fn only_fix(ts: &TestScene) -> String {
    the_fix(&check(ts)).to_owned()
}

/// The fix for two boxes, each `(id, size_m, ground point)`.
fn fix_of(first: (&str, [f32; 3], [f32; 3]), second: (&str, [f32; 3], [f32; 3])) -> String {
    let mut ts = empty_scene();
    for (id, size_m, at) in [first, second] {
        add(&mut ts, id, size_m, at);
    }
    only_fix(&ts)
}

// Equal boxes: the second ID moves away sideways on the side where it stands. Along Y the upper
// box is lifted, also when it is the first ID. The depth 0.30 is stored as 0.300000012, which
// must not give 0.31.
#[test]
fn fix_names_the_direction_that_separates() {
    for (at, fix) in [
        ([0.7, 0.0, 0.0], "move b by +0.30 m along X"),
        ([-0.7, 0.0, 0.0], "move b by -0.30 m along X"),
        ([0.0, 0.6, 0.0], "move b by +0.40 m along Y"),
        ([0.0, -0.6, 0.0], "move a by +0.40 m along Y"),
        ([0.0, 0.0, 0.8], "move b by +0.20 m along Z"),
        ([0.0, 0.0, -0.8], "move b by -0.20 m along Z"),
    ] {
        assert_eq!(only_fix(&two_boxes(UNIT, at)), fix, "b at {at:?}");
    }
}

// Distances are rounded up to 0.01 m: 0.234 → 0.24, 0.022 → 0.03 and 0.301 → 0.31 (rounded to
// the nearest, all three would be too short).
#[test]
fn fix_distance_is_rounded_up() {
    for (x, distance) in [(0.766, "0.24"), (0.978, "0.03"), (0.699, "0.31")] {
        assert_eq!(
            only_fix(&two_boxes(UNIT, [x, 0.0, 0.0])),
            format!("move b by +{distance} m along X"),
            "b at x = {x}"
        );
    }
}

// Rule 1: `b` starts at x = 0.2, 0.3 m before the end of the unit box `a`. The object with the
// smaller volume moves. The last `b` is the longest object but has the smaller volume (0.4 m³);
// it overlaps `a` by only 0.2 m in height, but nothing may be moved up or down, so the distance
// is larger than the depth.
#[test]
fn smaller_object_moves_sideways() {
    for (size_m, x, fix) in [
        ([0.6, 1.0, 1.0], 0.5, "move b by +0.30 m along X"),
        ([1.4, 1.0, 1.0], 0.9, "move a by -0.30 m along X"),
        ([2.0, 0.2, 1.0], 1.2, "move b by +0.30 m along X"),
    ] {
        let ts = two_boxes(size_m, [x, 0.0, 0.0]);
        assert_eq!(only_fix(&ts), fix, "b: {size_m:?}");
    }
    let found = check(&two_boxes([2.0, 0.2, 1.0], [1.2, 0.0, 0.0]));
    assert!(
        (found[0].details["depth_m"] - 0.2).abs() <= 0.01,
        "{found:?}"
    );
}

// Rule 1: with equal volumes the second ID moves. World-space bounds carry rounding: 20 m from
// the origin, equal boxes do not have exactly equal bounds.
#[test]
fn second_object_moves_sideways_when_the_volumes_are_equal() {
    for x in [0.0, 20.1, -33.3] {
        for (step, sign) in [(0.7, "+"), (-0.7, "-")] {
            let fix = fix_of(
                ("a", UNIT, [x, 0.0, 0.0]),
                ("b", UNIT, [x + step, 0.0, 0.0]),
            );
            assert_eq!(
                fix,
                format!("move b by {sign}0.30 m along X"),
                "a at x = {x}"
            );
        }
    }
}

// Rule 2: an object is lifted if its lowest point is more than 0.02 m above that of the other:
// a post 0.03 m above the bottom of a platform 0.5 m high moves up by 0.47 m (the limits for
// larger objects do not apply to it). At 0.01 m it must go sideways: from x = 0.25 to 2. A large
// box 0.05 m deep in a smaller one, which is under a quarter of it, is lifted too.
#[test]
fn only_a_sunk_object_is_lifted() {
    for (id, other) in [("post", "platform"), ("box", "platform")] {
        let fix = |y: f32| {
            fix_of(
                (other, [4.0, 0.5, 4.0], ORIGIN),
                (id, [0.5, 1.0, 0.5], [0.5, y, 0.1]),
            )
        };
        assert_eq!(fix(0.03), format!("move {id} by +0.47 m along Y"));
        assert_eq!(fix(0.01), format!("move {id} by +1.75 m along X"));
    }
    assert_eq!(
        fix_of(
            ("large", [2.0, 1.0, 2.0], [0.0, 0.45, 0.0]),
            ("small", [1.0, 0.5, 1.0], ORIGIN)
        ),
        "move large by +0.05 m along Y"
    );
}

/// The fix for a box `"top"` 2 × 1 × 2 m, `depth_m` deep in the top of the smaller box
/// `"support"`, 0.5 m high and `size_xz_m` wide at `x`, on the ground.
fn fix_in_support(depth_m: f32, size_xz_m: [f32; 2], x: f32) -> String {
    let [size_x, size_z] = size_xz_m;
    fix_of(
        ("support", [size_x, 0.5, size_z], [x, 0.0, 0.0]),
        ("top", [2.0, 1.0, 2.0], [0.0, 0.5 - depth_m, 0.0]),
    )
}

// Fourth amendment, rule 2: a larger object is lifted by at most 0.25 m. Deeper, the smaller one
// moves sideways: from x = −0.45 to 1.
#[test]
fn larger_object_is_lifted_by_at_most_a_quarter_metre() {
    let fix = |depth_m: f32| fix_in_support(depth_m, [1.5, 1.5], 0.3);
    assert_eq!(fix(0.05), "move top by +0.05 m along Y");
    assert_eq!(fix(0.24), "move top by +0.24 m along Y");
    assert_eq!(fix(0.26), "move support by +1.45 m along X");
}

// Fourth amendment, rule 2: a larger object is lifted only if the smaller one is under at least a
// fifth of its footprint (4 m²); otherwise it does not carry it. 0.9 m² is enough, 0.7 m² is not
// (from x = −0.05 to 1). What counts is the part below: of a support of 1.6 m² that starts at
// x = 0.7, only 0.48 m² are (0.3 m to the side).
#[test]
fn larger_object_is_lifted_only_off_what_carries_it() {
    assert_eq!(
        fix_in_support(0.1, [0.9, 1.0], 0.3),
        "move top by +0.10 m along Y"
    );
    assert_eq!(
        fix_in_support(0.1, [0.7, 1.0], 0.3),
        "move support by +1.05 m along X"
    );
    assert_eq!(
        fix_in_support(0.1, [1.0, 1.6], 1.2),
        "move support by +0.30 m along X"
    );
}

// Fourth amendment, rule 2: the limits are only for the larger object. A box is 0.4 m deep in the
// top of a unit box that stands 0.2 m further along X: equal or a little smaller, it is lifted; a
// little larger, the unit box moves sideways, from x = −0.3 to 0.51. Equal volumes may differ by
// rounding, as 20 m from the origin.
#[test]
fn only_the_larger_object_has_a_limit_for_lifting() {
    for upper in ["a", "z"] {
        for x in [0.0, 20.1, -33.3] {
            let fix = |width_m: f32| {
                fix_of(
                    ("lower", UNIT, [x + 0.2, 0.0, 0.0]),
                    (upper, [width_m, 1.0, 1.0], [x, 0.6, 0.0]),
                )
            };
            assert_eq!(fix(0.98), format!("move {upper} by +0.40 m along Y"));
            assert_eq!(fix(1.0), format!("move {upper} by +0.40 m along Y"));
            assert_eq!(fix(1.02), "move lower by +0.81 m along X", "x = {x}");
        }
    }
}

// Fourth amendment, rule 3: only the smaller object hangs. A lamp is 0.05 or 0.28 m deep in the
// underside of a ceiling slab (y from 2.5 to 2.8) and ends in it. The slab is neither lifted off
// the lamp nor pushed down through it: the lamp moves sideways, from x = 0.05 to 2.
#[test]
fn ceiling_slab_is_not_moved_for_a_lamp() {
    for depth_m in [0.05, 0.28] {
        for slab in ["ceiling", "slab"] {
            assert_eq!(
                fix_of(
                    (slab, [4.0, 0.3, 4.0], [0.0, 2.5, 0.0]),
                    ("lamp", [0.3, 0.4, 0.3], [0.2, 2.1 + depth_m, 0.1]),
                ),
                "move lamp by +1.95 m along X",
                "{depth_m} m deep"
            );
        }
    }
}

/// The fix for a tile 6 × 0.06 × 6 m and a box at `[x, 0.1]`, both on the ground, with these
/// catalog IDs.
fn fix_on_tile(tile: &str, id: &str, size_m: [f32; 3], x: f32, catalog: Option<&str>) -> String {
    let mut ts = empty_scene();
    add(&mut ts, "m_tile", [6.0, 0.06, 6.0], ORIGIN);
    add(&mut ts, id, size_m, [x, 0.0, 0.1]);
    let mut input = ts.input(&[]);
    for (object, catalog) in input.objects.iter_mut().zip([Some(tile), catalog]) {
        object.catalog = catalog.map(|id| CatalogInfo {
            id: id.to_owned(),
            tags: Vec::new(),
            dimensions_m: UNIT,
        });
    }
    the_fix(&check_input(input)).to_owned()
}

// Rule 2: on a road piece everything but a building is lifted, also if its volume is larger
// than that of the tile (2.16 m³), with the ID before or after the tile's.
#[test]
fn objects_are_lifted_onto_a_road() {
    for id in ["a", "z"] {
        for (size_m, catalog) in [
            ([5.0, 2.5, 2.0], Some("vehicle/garbage_truck")),
            ([0.5, 1.0, 0.5], Some("prop/barrel")),
            ([0.5, 1.7, 0.3], None),
        ] {
            assert_eq!(
                fix_on_tile("road/road_straight", id, size_m, 0.5, catalog),
                format!("move {id} by +0.06 m along Y"),
                "{catalog:?}"
            );
        }
    }
}

// Rule 2: a building is not lifted onto a road, nor the road over the building (that would be
// 5 m): the smaller object, the tile, moves from x = 3 to 0.5. Other flat pieces are no road:
// the truck (25 m³) stays on the ground, too, and the tile moves along Z from 3 to
// −0.9.
#[test]
fn neither_buildings_nor_roads_are_lifted() {
    for id in ["a", "z"] {
        let building = Some("building/commercial_a");
        assert_eq!(
            fix_on_tile("road/road_straight", id, [4.0, 5.0, 4.0], 2.5, building),
            "move m_tile by -2.50 m along X"
        );
        let truck = Some("vehicle/garbage_truck");
        assert_eq!(
            fix_on_tile("street/path_long", id, [5.0, 2.5, 2.0], 0.5, truck),
            "move m_tile by -3.90 m along Z"
        );
    }
}

// Rule 3 and equal shifts: a lamp (y from 2.15 to 2.75) hangs through a ceiling slab (2.5 to
// 2.7). Lamp down and slab up are the same 0.25 m; the smaller object moves. A cabinet (2 to 3)
// through a smaller plate (2.9 to 2.95): the plate moves up by 0.1 m.
#[test]
fn smaller_object_moves_when_the_shifts_are_equal() {
    for lamp in ["lamp", "z_lamp"] {
        assert_eq!(
            fix_of(
                ("slab", [4.0, 0.2, 4.0], [0.0, 2.5, 0.0]),
                (lamp, [0.3, 0.6, 0.3], [0.2, 2.15, 0.1]),
            ),
            format!("move {lamp} by -0.25 m along Y")
        );
    }
    for plate in ["a_plate", "plate"] {
        assert_eq!(
            fix_of(
                ("cabinet", UNIT, [0.0, 2.0, 0.0]),
                (plate, [1.2, 0.05, 1.2], [0.0, 2.9, 0.0]),
            ),
            format!("move {plate} by +0.10 m along Y")
        );
    }
}

// Rule 3: only an object that hangs from above moves down: a box 0.4 m deep in the underside of
// an equal box does not end above it, so the upper box is lifted.
#[test]
fn object_that_ends_inside_the_other_is_not_moved_down() {
    assert_eq!(
        fix_of(("a", UNIT, [0.0, 2.0, 0.0]), ("b", UNIT, [0.0, 1.4, 0.0])),
        "move a by +0.40 m along Y"
    );
}

// Rule 3: never below y = 0. A post 0.6 m high goes through a shelf 0.05 m thick and ends
// 0.1 m above its underside. From y = 0.3 it can move down by 0.1 m. From y = 0.05 it cannot,
// and the larger shelf is not lifted off it: the post moves sideways, from x = 0.05 to 0.5.
#[test]
fn fix_never_moves_an_object_below_the_ground() {
    let fix = |y: f32| {
        fix_of(
            ("post", [0.1, 0.6, 0.1], [0.1, y, 0.05]),
            ("shelf", [1.0, 0.05, 1.0], [0.0, y + 0.5, 0.0]),
        )
    };
    assert_eq!(fix(0.3), "move post by -0.10 m along Y");
    assert_eq!(fix(0.05), "move post by +0.45 m along X");
    assert_eq!(fix(0.0), "move post by +0.45 m along X");
}

// Rule 3: down, if no other move is allowed. `a` (y from 2 to 3) has only a top and a bottom, so
// no line along X or Z is inside it. `b` has the same height, so neither is lifted and neither
// hangs. Both could move down by 1 m; the smaller object does.
#[test]
fn fix_moves_down_when_no_other_move_is_allowed() {
    let plates = partial_box(UNIT, |n, _| n.y != 0.0);
    let mut ts = empty_scene();
    let at = [0.0, 2.0, 0.0];
    add_parts(
        &mut ts,
        "a",
        ObjectKind::Prop,
        vec![("plates", plates, ORIGIN)],
        at,
    );
    add(&mut ts, "b", [0.5, 1.0, 0.5], [0.1, 2.0, 0.1]);
    assert_eq!(only_fix(&ts), "move b by -1.00 m along Y");
}

// Rule 4: the box is larger than the room (27 m³ against 2.2 × 2.5 × 2.2 m) and still the one
// that moves: the outside of the east wall is at x = 1.1, the box starts at 0.9.
#[test]
fn fix_does_not_move_a_room_that_is_smaller_than_the_object() {
    for id in ["box", "sofa"] {
        let mut ts = empty_scene();
        ts.add_room("room", [2.0, 2.5, 2.0], ORIGIN);
        add(&mut ts, id, [3.0; 3], [2.4, 0.0, 0.0]);
        assert_eq!(only_fix(&ts), format!("move {id} by +0.20 m along X"));
    }
}

// Rule 4: of two rooms the second ID moves sideways, also if it is the larger one. The walls are
// 0.1 m thick: the outside of `a` is at x = ±2.1 and z = ±1.6. Standing 0.1 m deep on top of
// `a`, `b` (z from −1.55) is not lifted but moves 3.15 m.
#[test]
fn second_of_two_rooms_moves_sideways() {
    for (size_m, at, fix) in [
        (
            [6.0, 2.5, 3.0],
            [5.0, 0.0, 0.0],
            "move b by +0.20 m along X",
        ),
        (
            [6.0, 2.5, 3.0],
            [-5.0, 0.0, 0.0],
            "move b by -0.20 m along X",
        ),
        (
            [4.0, 2.5, 3.0],
            [0.0, 2.4, 0.05],
            "move b by +3.15 m along Z",
        ),
    ] {
        let mut ts = empty_scene();
        ts.add_room("a", [4.0, 2.5, 3.0], ORIGIN);
        ts.add_room("b", size_m, at);
        assert_eq!(only_fix(&ts), fix, "b at {at:?}");
    }
}

// A room is not told to move, whether its ID is the first or the second of the pair. The box is
// 0.4 m deep in the north wall (inner face z = −1.5) or in the west wall (x = −2).
#[test]
fn fix_does_not_move_a_room() {
    for id in ["box", "sofa"] {
        for (at, way) in [([0.0, 0.0, -1.4], "Z"), ([-1.9, 0.0, 0.0], "X")] {
            let mut ts = empty_scene();
            ts.add_room("room", [4.0, 2.5, 3.0], ORIGIN);
            add(&mut ts, id, UNIT, at);
            assert_eq!(only_fix(&ts), format!("move {id} by +0.40 m along {way}"));
        }
    }
}

// ---------------------------------------------------------------------------------------
// Scope: hidden objects and objects without a shape
// ---------------------------------------------------------------------------------------

// Scope: hidden objects and hidden parts do not take part.
#[test]
fn hidden_objects_and_parts_are_not_checked() {
    let mut ts = two_boxes(UNIT, [0.7, 0.0, 0.0]);
    assert_eq!(check(&ts).len(), 1, "visible");
    let b = ts.scene_mut().find_node("b").expect("group");
    ts.scene_mut().node_mut(b).visible = false;
    assert_eq!(check(&ts), [], "hidden object");
    ts.scene_mut().node_mut(b).visible = true;
    let part = ts.scene_mut().find_node("b/mesh").expect("part");
    ts.scene_mut().node_mut(part).visible = false;
    assert_eq!(check(&ts), [], "hidden part");
}

// Scope: only parts with a collision shape take part. `"endless"` has an infinite top.
#[test]
fn parts_without_a_shape_are_not_checked() {
    let mut ts = empty_scene();
    add(&mut ts, "box", UNIT, ORIGIN);
    add(&mut ts, "endless", [0.5, 3e38, 0.5], ORIGIN);
    let scene = ts.scene_mut();
    let part = scene.find_node("endless/mesh").expect("the box part");
    scene.node_mut(part).local =
        Transform::new(Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 2.0, 1.0));
    let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
    let geometry = ctx.world().object("endless").expect("object");
    assert!(!geometry.parts[0].has_shape(), "fixture");
    assert_eq!(check(&ts), []);
}

// ---------------------------------------------------------------------------------------
// Amendment: modular pieces
// ---------------------------------------------------------------------------------------

/// Two unit boxes 0.3 m deep in each other, with these catalog IDs.
fn check_catalog_pair(a: Option<&str>, b: Option<&str>) -> Vec<Diagnostic> {
    let ts = two_boxes(UNIT, [0.7, 0.0, 0.0]);
    let mut input = ts.input(&[]);
    for (object, id) in input.objects.iter_mut().zip([a, b]) {
        object.kind = ObjectKind::Prop;
        object.catalog = id.map(|id| CatalogInfo {
            id: id.to_owned(),
            tags: Vec::new(),
            dimensions_m: UNIT,
        });
    }
    check_input(input)
}

// Amendment: two `structure` or two `road` pieces are not compared.
#[test]
fn modular_pieces_of_one_category_are_not_compared() {
    for (a, b) in [
        (
            "structure/wall_doorway_square",
            "structure/door_rotate_square_a",
        ),
        ("structure/wall", "structure/wall"),
        ("road/road_straight", "road/road_straight_barrier"),
    ] {
        assert_eq!(check_catalog_pair(Some(a), Some(b)), [], "{a} and {b}");
    }
}

// Amendment: every other pair is compared: other categories (also two pieces of one), mixed
// categories, objects without catalog facts, and a category that only starts like one.
#[test]
fn all_other_catalog_pairs_are_compared() {
    for (a, b) in [
        (Some("structure/wall"), Some("prop/barrel")),
        (Some("furniture/table"), Some("structure/wall")),
        (Some("structure/wall"), Some("road/road_straight")),
        (Some("structure/wall"), None),
        (None, Some("road/road_straight")),
        (Some("road/road_straight"), Some("vehicle/sedan")),
        (Some("furniture/chair"), Some("furniture/chair")),
        (Some("building/house_a"), Some("building/house_a")),
        (Some("structure_kit/wall"), Some("structure/wall")),
    ] {
        let found = check_catalog_pair(a, b);
        assert_eq!(found.len(), 1, "{a:?} and {b:?}: {found:?}");
        assert!((found[0].details["depth_m"] - 0.3).abs() <= 0.01);
    }
}

// Amendment: a `structure` piece is compared with a room's walls: the box (z ∈ [−1.9, −0.9])
// is 0.4 m deep in the north wall.
#[test]
fn structure_piece_is_compared_with_a_room() {
    let mut ts = empty_scene();
    ts.add_room("room", [4.0, 2.5, 3.0], ORIGIN);
    ts.add_box("box", ObjectKind::Prop, UNIT, [0.0, 0.0, -1.4], 0.0);
    let mut input = ts.input(&[]);
    input.objects[1].catalog = Some(CatalogInfo {
        id: "structure/wall".to_owned(),
        tags: Vec::new(),
        dimensions_m: UNIT,
    });
    assert_overlap(
        &check_input(input),
        Severity::Error,
        ["box", "room"],
        ["box/mesh", "room/wall_north"],
        0.4,
    );
}

// ---------------------------------------------------------------------------------------
// Additions: correct scenes stay quiet
// ---------------------------------------------------------------------------------------

/// Adds an open container 1 × 0.6 × 1 with walls 0.05 m thick and a floor of `floor_m`.
fn add_tub(ts: &mut TestScene, floor_m: f32) {
    let floor = if floor_m == 0.0 {
        mesh(Primitive::Plane, [1.0, 0.0, 1.0])
    } else {
        mesh(Primitive::Box, [1.0, floor_m, 1.0])
    };
    let along_x = || mesh(Primitive::Box, [1.0, 0.6, 0.05]);
    let along_z = || mesh(Primitive::Box, [0.05, 0.6, 1.0]);
    add_parts(
        ts,
        "tub",
        ObjectKind::Prop,
        vec![
            ("floor", floor, ORIGIN),
            ("north", along_x(), [0.0, 0.0, -0.475]),
            ("south", along_x(), [0.0, 0.0, 0.475]),
            ("west", along_z(), [-0.475, 0.0, 0.0]),
            ("east", along_z(), [0.475, 0.0, 0.0]),
        ],
        ORIGIN,
    );
}

// Additions: a ball or box on the floor of an open container is not inside it; a box through
// its east wall (x ∈ [0.45, 0.5]) is: x ∈ [0.35, 0.65] needs 0.15 m.
#[test]
fn content_of_a_container_gives_no_diagnostics() {
    for floor_m in [0.1, 0.0] {
        let mut ts = empty_scene();
        add_tub(&mut ts, floor_m);
        add(&mut ts, "box", [0.3; 3], [0.1, floor_m, 0.1]);
        assert_eq!(check(&ts), [], "box, floor {floor_m}");

        let mut ts = empty_scene();
        add_tub(&mut ts, floor_m);
        let ball = mesh(Primitive::Sphere, [0.4; 3]);
        let parts = vec![("ball", ball, ORIGIN)];
        let at = [0.1, floor_m, 0.1];
        add_parts(&mut ts, "ball", ObjectKind::Prop, parts, at);
        assert_eq!(check(&ts), [], "ball, floor {floor_m}");
    }

    let mut ts = empty_scene();
    add_tub(&mut ts, 0.1);
    add(&mut ts, "box", [0.3; 3], [0.5, 0.1, 0.0]);
    assert_overlap(
        &check(&ts),
        Severity::Error,
        ["box", "tub"],
        ["box/mesh", "tub/east"],
        0.15,
    );
}

// Additions: a person on the first step (tread at 1/6 m, z ∈ [0.5, 0.75]) of stairs
// 1.2 × 1 × 1.5; at ground level (y ∈ [0, 1.7]) the person is 1/6 m deep in that step.
#[test]
fn person_on_a_stair_step_gives_no_diagnostics() {
    let scene = |y: f32| {
        let mut ts = empty_scene();
        let stairs = mesh(Primitive::Stairs, [1.2, 1.0, 1.5]);
        let parts = vec![("steps", stairs, ORIGIN)];
        add_parts(&mut ts, "stairs", PRIMITIVE, parts, ORIGIN);
        let size = [0.5, 1.7, 0.2];
        ts.add_box("person", ObjectKind::Character, size, [0.02, y, 0.62], 0.0);
        ts
    };
    assert_eq!(check(&scene(1.0 / 6.0)), []);
    let found = check(&scene(0.0));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        (found[0].details["depth_m"] - 1.0 / 6.0).abs() <= 0.01,
        "{found:?}"
    );
}

// Additions: a stool under a table (underside at 0.7) and a cup on it (top at 0.75). A stool
// 0.75 m high reaches 0.05 m into the top.
#[test]
fn objects_under_and_on_a_table_give_no_diagnostics() {
    let scene = |stool_m: f32| {
        let mut ts = empty_scene();
        let leg = || mesh(Primitive::Box, [0.04, 0.7, 0.04]);
        let top = mesh(Primitive::Box, [1.2, 0.05, 0.8]);
        let parts = vec![
            ("top", top, [0.0, 0.7, 0.0]),
            ("leg_0", leg(), [-0.58, 0.0, -0.38]),
            ("leg_1", leg(), [-0.58, 0.0, 0.38]),
            ("leg_2", leg(), [0.58, 0.0, -0.38]),
            ("leg_3", leg(), [0.58, 0.0, 0.38]),
        ];
        add_parts(&mut ts, "table", ObjectKind::Prop, parts, ORIGIN);
        add(&mut ts, "stool", [0.4, stool_m, 0.4], [0.1, 0.0, 0.1]);
        add(&mut ts, "cup", [0.1, 0.12, 0.1], [0.4, 0.75, 0.2]);
        ts
    };
    assert_eq!(check(&scene(0.45)), []);
    assert_eq!(check(&scene(0.7)), [], "touching the underside");
    assert_overlap(
        &check(&scene(0.75)),
        Severity::Warning,
        ["stool", "table"],
        ["stool/mesh", "table/top"],
        0.05,
    );
}

// ---------------------------------------------------------------------------------------
// AC8: registry
// ---------------------------------------------------------------------------------------

// AC8: `default_validators()` contains the interpenetration validator exactly once.
#[test]
fn interpenetration_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "interpenetration").count(),
        1,
        "registered validators: {names:?}"
    );
}

// Scope / AC8: the name is `"interpenetration"` and `codes()` lists exactly the one code.
#[test]
fn name_and_codes() {
    assert_eq!(Interpenetration.name(), "interpenetration");
    assert_eq!(Interpenetration.codes(), [CODE]);
}
