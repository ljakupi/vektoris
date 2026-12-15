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
/// `parts` and the depth, and the fix text of the issue.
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
    let [a, b] = objects;
    assert_eq!(d.fix, format!("move {a} or {b} apart by at least {depth}"));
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

// Amendment: `b` (x ∈ [0, 1], y ∈ [0.85, 1.85]) is 0.15 m deep in the top of `a`. Without its
// bottom face, or with one triangle of it missing, vertical lines leave `a` without having
// entered it. One such line is enough: Y is ignored although other vertical lines give 0.15,
// and the smallest remaining shift is 0.5 m along X.
#[test]
fn axis_with_an_unreliable_line_is_ignored() {
    let at = [0.5, 0.85, 0.0];
    assert_shell(&partial_a(UNIT, |_, _| true, UNIT, at), 0.15);
    assert_shell(&partial_a(UNIT, |n, _| n != -Vec3::Y, UNIT, at), 0.5);
    for missing in [0, 1] {
        let keep = |n: Vec3, nth: usize| n != -Vec3::Y || nth != missing;
        assert_shell(&partial_a(UNIT, keep, UNIT, at), 0.5);
    }
}

// Amendment: one triangle is missing from three faces, so every axis has unreliable lines (and
// reliable ones beside them). Then no axis is ignored: equal boxes, 0.6 m along Z.
#[test]
fn unreliable_lines_on_every_axis_are_not_ignored() {
    let size = [1.0, 0.8, 0.6];
    let keep = |n: Vec3, nth: usize| n.element_sum() > 0.0 || nth == 1;
    assert_shell(&partial_a(size, keep, size, ORIGIN), 0.6);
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
