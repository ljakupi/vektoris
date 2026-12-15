//! Tests for the room and ground generators (issue #20, criteria 1–7).
//!
//! Geometry is probed with a two-sided Möller–Trumbore ray–triangle test in f64 over
//! segments, so the tests do not depend on how walls are split into boxes.
//!
//! Rules pinned here where the issue leaves room:
//! - Parts, in order: `floor`, `wall_north`, `wall_south`, `wall_east`, `wall_west`, then
//!   `ceiling` when enabled; exactly one (merged) mesh per part name.
//! - Walls meet at the corners: the outer wall footprint is the full rectangle
//!   `[-x/2 - t, x/2 + t] × [-z/2 - t, z/2 + t]` (no notch at a corner).
//! - Walls reach from the floor (`y ≤ 0`) to exactly `y = size.y`; the floor slab's top is
//!   at `y = 0` and its bottom below it; the ceiling's bottom face is at `y = size.y`.
//! - An opening fits when width and height are > 0, the sill is ≥ 0, every value is
//!   finite, `offset ± width/2` lies within `±length/2` of the interior wall length
//!   (north/south: `size.x`, east/west: `size.z`) and `[sill, sill + height]` lies within
//!   `[0, size.y]`, edges inclusive (same rule as the shot validator's
//!   `OPENING_OUTSIDE_WALL`). Otherwise `OpeningOutsideWall { index }`.
//! - Two openings overlap when they are on the same wall and their open rectangles
//!   (along-wall span × vertical span) intersect with positive area; touching edges and
//!   openings on different walls are allowed. Reported as `{ a, b }` with `a < b`, the
//!   first pair in lexicographic order.
//! - Check order: sizes (`InvalidSize`), then every opening's fit in index order, then
//!   overlaps.
//! - `size_m` components and `wall_thickness_m` must be finite and > 0; ground sizes too.

use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{DVec3, Vec3};
use vektoris_core::mesh::Mesh;

use super::{GeneratorError, Opening, OpeningKind, RoomOptions, Wall, ground, room};
use super::{NodeRole, room_part_role};

const EPS: f64 = 1e-4;

/// Interior size of the reference room (criterion 1).
const SIZE: Vec3 = Vec3::new(5.0, 2.7, 4.0);
/// Default wall thickness.
const T: f64 = 0.1;

const WALL_NAMES: [&str; 5] = [
    "floor",
    "wall_north",
    "wall_south",
    "wall_east",
    "wall_west",
];

fn hex(s: &str) -> LinearRgb {
    LinearRgb::from(s.parse::<Srgb8>().expect("valid hex colour in test"))
}

fn plain_room(options: &RoomOptions) -> Vec<(String, Mesh)> {
    room(SIZE, &[], options).expect("valid room")
}

fn part<'a>(parts: &'a [(String, Mesh)], name: &str) -> &'a Mesh {
    let found: Vec<_> = parts.iter().filter(|(n, _)| n == name).collect();
    assert_eq!(found.len(), 1, "expected exactly one part named {name}");
    &found[0].1
}

fn d(v: [f64; 3]) -> DVec3 {
    DVec3::from_array(v)
}

/// Two-sided ray–triangle intersection; returns the ray parameter `t` (edges inclusive
/// with a tiny tolerance).
fn ray_triangle(o: DVec3, dir: DVec3, a: DVec3, b: DVec3, c: DVec3) -> Option<f64> {
    let e1 = b - a;
    let e2 = c - a;
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = dir.dot(q) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    Some(e2.dot(q) * inv)
}

/// First hit on the segment `from → to`: distance from `from` in metres and part name.
/// Hits within 1e-6 m of either endpoint are ignored.
fn first_hit(parts: &[(String, Mesh)], from: [f64; 3], to: [f64; 3]) -> Option<(f64, String)> {
    let (from, to) = (d(from), d(to));
    let len = (to - from).length();
    let dir = (to - from) / len;
    let mut best: Option<(f64, String)> = None;
    for (name, mesh) in parts {
        let pos = mesh.positions();
        for tri in mesh.indices().as_chunks::<3>().0.iter() {
            let [a, b, c] = tri.map(|i| pos[i as usize].as_dvec3());
            if let Some(t) = ray_triangle(from, dir, a, b, c)
                && t > 1e-6
                && t < len - 1e-6
                && best.as_ref().is_none_or(|(bt, _)| t < *bt)
            {
                best = Some((t, name.clone()));
            }
        }
    }
    best
}

fn assert_hit(parts: &[(String, Mesh)], from: [f64; 3], to: [f64; 3], dist: f64, name: &str) {
    let hit = first_hit(parts, from, to);
    let Some((t, n)) = hit else {
        panic!("segment {from:?} -> {to:?} hit nothing, expected {name} at {dist} m");
    };
    assert!(
        (t - dist).abs() < EPS && n == name,
        "segment {from:?} -> {to:?}: first hit {n} at {t} m, expected {name} at {dist} m"
    );
}

fn assert_clear(parts: &[(String, Mesh)], from: [f64; 3], to: [f64; 3]) {
    let hit = first_hit(parts, from, to);
    assert!(
        hit.is_none(),
        "segment {from:?} -> {to:?} should be clear, hit {hit:?}"
    );
}

fn opening(wall: Wall, kind: OpeningKind, offset_m: f32, width_m: f32, height_m: f32) -> Opening {
    Opening {
        wall,
        kind,
        offset_m,
        width_m,
        height_m,
        sill_m: None,
    }
}

fn bounds_eq(actual: Vec3, expected: [f64; 3], what: &str) {
    let a = actual.as_dvec3();
    assert!(
        (a - d(expected)).abs().max_element() < EPS,
        "{what}: {a:?}, expected {expected:?}"
    );
}

// ---------------------------------------------------------------- criterion 1

// AC1: floor top at y = 0 (bounds and a downward ray), slab below y = 0.
#[test]
fn floor_top_is_at_y_zero() {
    let parts = plain_room(&RoomOptions::default());
    let floor = part(&parts, "floor").bounds();
    assert!(floor.max.y.abs() < 1e-5, "floor top {}", floor.max.y);
    assert!(floor.min.y < 0.0, "floor slab must lie below y = 0");
    assert!(
        floor.min.x <= -2.5 && floor.max.x >= 2.5 && floor.min.z <= -2.0 && floor.max.z >= 2.0,
        "floor must cover the interior, bounds {floor:?}"
    );
    for (x, z) in [(0.0, 0.0), (2.4, 1.9), (-2.4, -1.9), (1.0, -1.5)] {
        assert_hit(&parts, [x, 1.0, z], [x, -5.0, z], 1.0, "floor");
    }
}

// AC1: the interior is clear: segments between points just inside the interior hit nothing.
#[test]
fn interior_is_clear_of_geometry() {
    for ceiling in [false, true] {
        let parts = plain_room(&RoomOptions {
            ceiling,
            ..RoomOptions::default()
        });
        let xs = [-2.49, 0.0, 2.49];
        let ys = [0.01, 1.35, 2.69];
        let zs = [-1.99, 0.0, 1.99];
        let mut points = Vec::new();
        for &x in &xs {
            for &y in &ys {
                for &z in &zs {
                    points.push([x, y, z]);
                }
            }
        }
        for (i, &p) in points.iter().enumerate() {
            for &q in &points[i + 1..] {
                assert_clear(&parts, p, q);
            }
        }
    }
}

// AC1: inner wall faces at x = ±2.5, z = ±2, each owned by the named wall part.
#[test]
fn inner_wall_faces_at_half_interior_size() {
    let parts = plain_room(&RoomOptions::default());
    for y in [0.05, 1.35, 2.65] {
        for off in [-1.5, 0.0, 1.5] {
            assert_hit(&parts, [0.0, y, off], [10.0, y, off], 2.5, "wall_east");
            assert_hit(&parts, [0.0, y, off], [-10.0, y, off], 2.5, "wall_west");
            assert_hit(&parts, [off, y, 0.0], [off, y, -10.0], 2.0, "wall_north");
            assert_hit(&parts, [off, y, 0.0], [off, y, 10.0], 2.0, "wall_south");
        }
    }
}

// AC1 (scope): walls are 0.1 m thick outside the interior; outer faces at ±2.6 / ±2.1.
#[test]
fn walls_are_thick_outside_the_interior() {
    let parts = plain_room(&RoomOptions::default());
    let y = 1.35;
    assert_hit(
        &parts,
        [10.0, y, 0.5],
        [0.0, y, 0.5],
        10.0 - (2.5 + T),
        "wall_east",
    );
    assert_hit(
        &parts,
        [-10.0, y, 0.5],
        [0.0, y, 0.5],
        10.0 - (2.5 + T),
        "wall_west",
    );
    assert_hit(
        &parts,
        [0.5, y, -10.0],
        [0.5, y, 0.0],
        10.0 - (2.0 + T),
        "wall_north",
    );
    assert_hit(
        &parts,
        [0.5, y, 10.0],
        [0.5, y, 0.0],
        10.0 - (2.0 + T),
        "wall_south",
    );
}

// AC1 (scope): wall thickness comes from the options.
#[test]
fn wall_thickness_option_is_respected() {
    let parts = plain_room(&RoomOptions {
        wall_thickness_m: 0.25,
        ..RoomOptions::default()
    });
    let y = 1.0;
    assert_hit(
        &parts,
        [10.0, y, 0.0],
        [0.0, y, 0.0],
        10.0 - 2.75,
        "wall_east",
    );
    assert_hit(
        &parts,
        [0.0, y, -10.0],
        [0.0, y, 0.0],
        10.0 - 2.25,
        "wall_north",
    );
    // Inner faces unchanged.
    assert_hit(&parts, [0.0, y, 0.0], [10.0, y, 0.0], 2.5, "wall_east");
    assert_hit(&parts, [0.0, y, 0.0], [0.0, y, -10.0], 2.0, "wall_north");
}

// AC1 (pinned): walls meet at the corners; the outer footprint is a full rectangle.
#[test]
fn corners_are_closed() {
    let parts = plain_room(&RoomOptions::default());
    let y = 1.0;
    let (cx, cz) = (2.5 + T / 2.0, 2.0 + T / 2.0); // inside the corner columns
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            // Along Z from outside, through the corner column: first hit at the outer
            // face |z| = 2.1.
            let hit = first_hit(&parts, [sx * cx, y, sz * 10.0], [sx * cx, y, 0.0])
                .expect("corner column must block the ray");
            assert!(
                (hit.0 - (10.0 - (2.0 + T))).abs() < EPS,
                "corner ({sx}, {sz}) z: {hit:?}"
            );
            // Along X from outside: first hit at the outer face |x| = 2.6.
            let hit = first_hit(&parts, [sx * 10.0, y, sz * cz], [0.0, y, sz * cz])
                .expect("corner column must block the ray");
            assert!(
                (hit.0 - (10.0 - (2.5 + T))).abs() < EPS,
                "corner ({sx}, {sz}) x: {hit:?}"
            );
        }
    }
}

// AC1 (pinned): walls reach from the floor to exactly the interior height.
#[test]
fn walls_span_floor_to_interior_height() {
    let parts = plain_room(&RoomOptions::default());
    for name in &WALL_NAMES[1..] {
        let b = part(&parts, name).bounds();
        assert!((b.max.y - 2.7).abs() < 1e-5, "{name} top {}", b.max.y);
        assert!(
            b.min.y <= 1e-5 && b.min.y >= -0.1 - 1e-5,
            "{name} bottom {}",
            b.min.y
        );
    }
    // Above the walls an open room has nothing: a ray at y = 2.75 crosses freely.
    assert_clear(&parts, [-10.0, 2.75, 0.0], [10.0, 2.75, 0.0]);
    assert_clear(&parts, [0.0, 2.75, -10.0], [0.0, 2.75, 10.0]);
}

// AC1 (scope): wall bounds per part.
#[test]
fn wall_part_bounds() {
    let parts = plain_room(&RoomOptions::default());
    let north = part(&parts, "wall_north").bounds();
    assert!(
        (north.max.z + 2.0).abs() < 1e-5 && (north.min.z + 2.1).abs() < 1e-5,
        "{north:?}"
    );
    let south = part(&parts, "wall_south").bounds();
    assert!(
        (south.min.z - 2.0).abs() < 1e-5 && (south.max.z - 2.1).abs() < 1e-5,
        "{south:?}"
    );
    let east = part(&parts, "wall_east").bounds();
    assert!(
        (east.min.x - 2.5).abs() < 1e-5 && (east.max.x - 2.6).abs() < 1e-5,
        "{east:?}"
    );
    let west = part(&parts, "wall_west").bounds();
    assert!(
        (west.max.x + 2.5).abs() < 1e-5 && (west.min.x + 2.6).abs() < 1e-5,
        "{west:?}"
    );
}

// ---------------------------------------------------------------- criterion 2

fn south_door() -> Opening {
    // Door centre at x = 0.5 (offset toward +X on the south wall), 0.9 wide, 2.1 high.
    opening(Wall::South, OpeningKind::Door, 0.5, 0.9, 2.1)
}

// AC2: a ray through the door centre along −Z from outside enters the room.
#[test]
fn door_lets_a_ray_into_the_room() {
    let parts = room(SIZE, &[south_door()], &RoomOptions::default()).expect("valid room");
    assert_clear(&parts, [0.5, 1.05, 10.0], [0.5, 1.05, 0.0]);
    // Default door sill is 0: just above the floor is open too.
    assert_clear(&parts, [0.5, 0.05, 10.0], [0.5, 0.05, 0.0]);
    // Near the side edges, inside the opening.
    assert_clear(&parts, [0.07, 1.0, 10.0], [0.07, 1.0, 0.0]);
    assert_clear(&parts, [0.93, 1.0, 10.0], [0.93, 1.0, 0.0]);
}

// AC2: a ray 0.1 m above the door top hits the wall's outer face.
#[test]
fn ray_above_door_hits_wall() {
    let parts = room(SIZE, &[south_door()], &RoomOptions::default()).expect("valid room");
    assert_hit(
        &parts,
        [0.5, 2.2, 10.0],
        [0.5, 2.2, 0.0],
        10.0 - (2.0 + T),
        "wall_south",
    );
    // Beside the door (and at the mirrored offset) the wall is solid.
    assert_hit(
        &parts,
        [-0.5, 1.05, 10.0],
        [-0.5, 1.05, 0.0],
        10.0 - (2.0 + T),
        "wall_south",
    );
    assert_hit(
        &parts,
        [1.0, 1.05, 10.0],
        [1.0, 1.05, 0.0],
        10.0 - (2.0 + T),
        "wall_south",
    );
    assert_hit(
        &parts,
        [0.0, 1.05, 10.0],
        [0.0, 1.05, 0.0],
        10.0 - (2.0 + T),
        "wall_south",
    );
    // The other walls are unaffected.
    assert_hit(
        &parts,
        [0.5, 1.05, 0.0],
        [0.5, 1.05, -10.0],
        2.0,
        "wall_north",
    );
}

// ---------------------------------------------------------------- criterion 3

fn north_window() -> Opening {
    // Window centre at x = -1.0, 1.0 wide, 1.2 high, default sill 0.9 → y in [0.9, 2.1].
    opening(Wall::North, OpeningKind::Window, -1.0, 1.0, 1.2)
}

// AC3: below the default sill (y = 0.5) the window column is wall.
#[test]
fn ray_below_window_sill_hits_wall() {
    let parts = room(SIZE, &[north_window()], &RoomOptions::default()).expect("valid room");
    assert_hit(
        &parts,
        [-1.0, 0.5, -10.0],
        [-1.0, 0.5, 0.0],
        10.0 - (2.0 + T),
        "wall_north",
    );
    assert_hit(
        &parts,
        [-1.0, 0.85, -10.0],
        [-1.0, 0.85, 0.0],
        10.0 - (2.0 + T),
        "wall_north",
    );
}

// AC3: at sill + height/2 = 1.5 the ray passes; the hole is the rectangle
// x in [-1.5, -0.5], y in [0.9, 2.1].
#[test]
fn ray_through_window_centre_passes() {
    let parts = room(SIZE, &[north_window()], &RoomOptions::default()).expect("valid room");
    assert_clear(&parts, [-1.0, 1.5, -10.0], [-1.0, 1.5, 0.0]);
    assert_clear(&parts, [-1.0, 0.95, -10.0], [-1.0, 0.95, 0.0]);
    assert_clear(&parts, [-1.0, 2.05, -10.0], [-1.0, 2.05, 0.0]);
    assert_clear(&parts, [-1.45, 1.5, -10.0], [-1.45, 1.5, 0.0]);
    assert_clear(&parts, [-0.55, 1.5, -10.0], [-0.55, 1.5, 0.0]);
    let outer = 10.0 - (2.0 + T);
    assert_hit(
        &parts,
        [-1.0, 2.15, -10.0],
        [-1.0, 2.15, 0.0],
        outer,
        "wall_north",
    );
    assert_hit(
        &parts,
        [-1.55, 1.5, -10.0],
        [-1.55, 1.5, 0.0],
        outer,
        "wall_north",
    );
    assert_hit(
        &parts,
        [-0.45, 1.5, -10.0],
        [-0.45, 1.5, 0.0],
        outer,
        "wall_north",
    );
    assert_hit(
        &parts,
        [1.0, 1.5, -10.0],
        [1.0, 1.5, 0.0],
        outer,
        "wall_north",
    );
}

// AC3 (scope): an explicit sill overrides the default.
#[test]
fn explicit_sill_is_used() {
    let w = Opening {
        sill_m: Some(1.2),
        ..north_window()
    };
    let parts = room(SIZE, &[w], &RoomOptions::default()).expect("valid room");
    let outer = 10.0 - (2.0 + T);
    assert_hit(
        &parts,
        [-1.0, 1.0, -10.0],
        [-1.0, 1.0, 0.0],
        outer,
        "wall_north",
    );
    assert_clear(&parts, [-1.0, 1.8, -10.0], [-1.0, 1.8, 0.0]);
    assert_clear(&parts, [-1.0, 2.35, -10.0], [-1.0, 2.35, 0.0]);
    assert_hit(
        &parts,
        [-1.0, 2.45, -10.0],
        [-1.0, 2.45, 0.0],
        outer,
        "wall_north",
    );
}

// AC2/AC3 (scope): offsets on east/west walls run toward +Z.
#[test]
fn east_and_west_offsets_run_toward_positive_z() {
    let openings = [
        opening(Wall::East, OpeningKind::Window, 1.0, 0.8, 1.0),
        opening(Wall::West, OpeningKind::Door, -1.0, 0.8, 2.0),
    ];
    let parts = room(SIZE, &openings, &RoomOptions::default()).expect("valid room");
    let outer = 10.0 - (2.5 + T);
    // East window: z = 1.0, y in [0.9, 1.9].
    assert_clear(&parts, [10.0, 1.4, 1.0], [0.0, 1.4, 1.0]);
    assert_hit(
        &parts,
        [10.0, 1.4, -1.0],
        [0.0, 1.4, -1.0],
        outer,
        "wall_east",
    );
    assert_hit(
        &parts,
        [10.0, 0.5, 1.0],
        [0.0, 0.5, 1.0],
        outer,
        "wall_east",
    );
    // West door: z = -1.0, y in [0, 2.0].
    assert_clear(&parts, [-10.0, 1.0, -1.0], [0.0, 1.0, -1.0]);
    assert_hit(
        &parts,
        [-10.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
        outer,
        "wall_west",
    );
    assert_hit(
        &parts,
        [-10.0, 2.1, -1.0],
        [0.0, 2.1, -1.0],
        outer,
        "wall_west",
    );
}

// ---------------------------------------------------------------- criterion 4

fn room_err(openings: &[Opening]) -> GeneratorError {
    room(SIZE, openings, &RoomOptions::default()).expect_err("room must be rejected")
}

fn assert_outside(openings: &[Opening], index: usize) {
    match room_err(openings) {
        GeneratorError::OpeningOutsideWall { index: i, reason } => {
            assert_eq!(i, index, "wrong opening index");
            assert!(!reason.is_empty());
        }
        e => panic!("expected OpeningOutsideWall {{ index: {index} }}, got {e:?}"),
    }
}

// AC4: openings wider than or extending past the wall.
#[test]
fn opening_exceeding_wall_width_is_rejected() {
    // North wall is 5 m long.
    assert_outside(
        &[opening(Wall::North, OpeningKind::Window, 0.0, 5.2, 1.0)],
        0,
    );
    assert_outside(
        &[opening(Wall::North, OpeningKind::Window, 2.3, 1.0, 1.0)],
        0,
    );
    assert_outside(
        &[opening(Wall::South, OpeningKind::Door, -2.2, 0.9, 2.0)],
        0,
    );
    // East wall is only 4 m long: 4.5 m fits north but not east.
    assert_outside(
        &[opening(Wall::East, OpeningKind::Window, 0.0, 4.5, 1.0)],
        0,
    );
    assert_outside(&[opening(Wall::West, OpeningKind::Door, 1.8, 0.9, 2.0)], 0);
    // The index of the offending opening is reported.
    assert_outside(
        &[
            opening(Wall::North, OpeningKind::Window, 0.0, 1.0, 1.0),
            opening(Wall::East, OpeningKind::Window, 0.0, 4.5, 1.0),
        ],
        1,
    );
}

// AC4: openings taller than the wall (including the default window sill).
#[test]
fn opening_exceeding_wall_height_is_rejected() {
    assert_outside(&[opening(Wall::South, OpeningKind::Door, 0.0, 0.9, 2.8)], 0);
    // Window: default sill 0.9 + 2.0 = 2.9 > 2.7 (a door of the same height would fit).
    assert_outside(
        &[opening(Wall::North, OpeningKind::Window, 0.0, 1.0, 2.0)],
        0,
    );
    room(
        SIZE,
        &[opening(Wall::North, OpeningKind::Door, 0.0, 1.0, 2.0)],
        &RoomOptions::default(),
    )
    .expect("door of 2.0 m fits");
    let high = Opening {
        sill_m: Some(2.0),
        ..opening(Wall::East, OpeningKind::Window, 0.0, 1.0, 1.0)
    };
    assert_outside(&[high], 0);
    let negative_sill = Opening {
        sill_m: Some(-0.1),
        ..opening(Wall::East, OpeningKind::Window, 0.0, 1.0, 1.0)
    };
    assert_outside(&[negative_sill], 0);
}

// AC4 (pinned): non-positive or non-finite opening values are OpeningOutsideWall.
#[test]
fn degenerate_openings_are_rejected() {
    let base = opening(Wall::North, OpeningKind::Window, 0.0, 1.0, 1.0);
    for bad in [
        Opening {
            width_m: 0.0,
            ..base
        },
        Opening {
            width_m: -1.0,
            ..base
        },
        Opening {
            height_m: 0.0,
            ..base
        },
        Opening {
            height_m: -0.5,
            ..base
        },
        Opening {
            width_m: f32::NAN,
            ..base
        },
        Opening {
            offset_m: f32::NAN,
            ..base
        },
        Opening {
            offset_m: f32::INFINITY,
            ..base
        },
        Opening {
            height_m: f32::INFINITY,
            ..base
        },
        Opening {
            sill_m: Some(f32::NAN),
            ..base
        },
    ] {
        assert_outside(&[bad], 0);
    }
}

// AC4 (pinned): edges are inclusive, like the shot validator.
#[test]
fn openings_touching_wall_edges_are_accepted() {
    let ok = [
        // Full interior length of the north wall, below the top.
        opening(Wall::North, OpeningKind::Window, 0.0, 5.0, 1.0),
        // Flush with the south wall's +X end.
        opening(Wall::South, OpeningKind::Door, 2.0, 1.0, 2.0),
        // Full height door on the east wall.
        opening(Wall::East, OpeningKind::Door, 0.0, 1.0, 2.7),
        // Window whose top touches the wall top: 0.9 + 1.8 = 2.7.
        opening(Wall::West, OpeningKind::Window, -1.5, 1.0, 1.8),
    ];
    let parts = room(SIZE, &ok, &RoomOptions::default()).expect("openings on the edges fit");
    // The full-length window is open right up to the interior corner.
    assert_clear(&parts, [2.45, 1.4, -10.0], [2.45, 1.4, 0.0]);
    assert_clear(&parts, [-2.45, 1.4, -10.0], [-2.45, 1.4, 0.0]);
    // The full-height door is open near the top.
    assert_clear(&parts, [10.0, 2.65, 0.0], [0.0, 2.65, 0.0]);
}

fn assert_overlap(openings: &[Opening], a: usize, b: usize) {
    assert_eq!(
        room_err(openings),
        GeneratorError::OverlappingOpenings { a, b },
        "openings {openings:?}"
    );
}

// AC4: overlapping openings on the same wall.
#[test]
fn overlapping_openings_are_rejected() {
    assert_overlap(
        &[
            opening(Wall::North, OpeningKind::Window, 0.0, 1.0, 1.0),
            opening(Wall::North, OpeningKind::Window, 0.8, 1.0, 1.0),
        ],
        0,
        1,
    );
    // A door and a window whose vertical spans overlap ([0, 2.1] and [0.9, 1.9]).
    assert_overlap(
        &[
            opening(Wall::East, OpeningKind::Door, 0.0, 1.0, 2.1),
            opening(Wall::East, OpeningKind::Window, 0.5, 1.0, 1.0),
        ],
        0,
        1,
    );
    // The pair indices skip non-overlapping openings; a < b.
    assert_overlap(
        &[
            opening(Wall::South, OpeningKind::Window, -1.5, 1.0, 1.0),
            opening(Wall::North, OpeningKind::Window, 1.0, 1.0, 1.0),
            opening(Wall::South, OpeningKind::Window, 1.5, 1.0, 1.0),
            opening(Wall::North, OpeningKind::Window, 1.2, 0.5, 0.5),
        ],
        1,
        3,
    );
}

// AC4 (pinned): touching openings, vertically separated openings and openings on
// different walls do not overlap.
#[test]
fn touching_or_separate_openings_are_accepted() {
    let ok = [
        // Side by side on the north wall, sharing the edge x = 0.
        opening(Wall::North, OpeningKind::Window, -0.5, 1.0, 1.0),
        opening(Wall::North, OpeningKind::Window, 0.5, 1.0, 1.0),
        // Stacked on the south wall: [0.0, 1.0] and [1.0, 2.0] share the edge y = 1.
        Opening {
            sill_m: Some(0.0),
            ..opening(Wall::South, OpeningKind::Window, 0.0, 1.0, 1.0)
        },
        Opening {
            sill_m: Some(1.0),
            ..opening(Wall::South, OpeningKind::Window, 0.0, 1.0, 1.0)
        },
        // Same offset on different walls.
        opening(Wall::East, OpeningKind::Window, 0.0, 1.0, 1.0),
        opening(Wall::West, OpeningKind::Window, 0.0, 1.0, 1.0),
    ];
    let parts = room(SIZE, &ok, &RoomOptions::default()).expect("no overlap");
    assert_clear(&parts, [-0.5, 1.4, -10.0], [-0.5, 1.4, 0.0]);
    assert_clear(&parts, [0.5, 1.4, -10.0], [0.5, 1.4, 0.0]);
    assert_clear(&parts, [0.0, 0.5, 10.0], [0.0, 0.5, 0.0]);
    assert_clear(&parts, [0.0, 1.5, 10.0], [0.0, 1.5, 0.0]);
}

// AC4 (pinned): fit errors are reported before overlaps.
#[test]
fn fit_errors_come_before_overlaps() {
    assert_outside(
        &[
            opening(Wall::North, OpeningKind::Window, 0.0, 1.0, 1.0),
            opening(Wall::North, OpeningKind::Window, 0.2, 1.0, 1.0),
            opening(Wall::South, OpeningKind::Window, 0.0, 9.0, 1.0),
        ],
        2,
    );
}

// AC4 (scope): invalid room sizes and wall thickness.
#[test]
fn invalid_room_sizes_are_rejected() {
    let opts = RoomOptions::default();
    for size in [
        Vec3::new(0.0, 2.7, 4.0),
        Vec3::new(5.0, -2.7, 4.0),
        Vec3::new(5.0, 2.7, 0.0),
        Vec3::new(f32::NAN, 2.7, 4.0),
        Vec3::new(5.0, f32::INFINITY, 4.0),
    ] {
        let err = room(size, &[], &opts).expect_err("invalid size");
        assert!(
            matches!(err, GeneratorError::InvalidSize { reason } if !reason.is_empty()),
            "size {size:?}: {err:?}"
        );
    }
    for t in [0.0, -0.1, f32::NAN, f32::INFINITY] {
        let opts = RoomOptions {
            wall_thickness_m: t,
            ..RoomOptions::default()
        };
        let err = room(SIZE, &[], &opts).expect_err("invalid thickness");
        assert!(
            matches!(err, GeneratorError::InvalidSize { .. }),
            "thickness {t}: {err:?}"
        );
    }
    // Size errors come before opening errors.
    let err = room(
        Vec3::new(0.0, 2.7, 4.0),
        &[opening(Wall::North, OpeningKind::Window, 0.0, 9.0, 1.0)],
        &opts,
    )
    .expect_err("invalid size");
    assert!(matches!(err, GeneratorError::InvalidSize { .. }), "{err:?}");
}

// ---------------------------------------------------------------- criterion 5

// AC5: with a ceiling, a `ceiling` part has its bottom face at y = 2.7.
#[test]
fn ceiling_part_at_room_height() {
    let opts = RoomOptions {
        ceiling: true,
        ..RoomOptions::default()
    };
    let parts = plain_room(&opts);
    let ceiling = part(&parts, "ceiling");
    let b = ceiling.bounds();
    assert!((b.min.y - 2.7).abs() < 1e-5, "ceiling bottom {}", b.min.y);
    assert!(b.max.y > 2.7, "ceiling must have thickness above y = 2.7");
    for (x, z) in [(0.0, 0.0), (2.4, 1.9), (-2.4, -1.9)] {
        assert_hit(&parts, [x, 1.0, z], [x, 20.0, z], 1.7, "ceiling");
    }
    assert_eq!(ceiling.base_color(), opts.ceiling_color);
}

// AC5: without a ceiling there is no ceiling part and the room is open above.
#[test]
fn no_ceiling_by_default() {
    let parts = plain_room(&RoomOptions::default());
    assert!(parts.iter().all(|(n, _)| n != "ceiling"));
    for (x, z) in [(0.0, 0.0), (2.4, 1.9), (-2.4, -1.9)] {
        assert_clear(&parts, [x, 1.0, z], [x, 20.0, z]);
    }
}

// ---------------------------------------------------------------- criterion 6

// AC6: ground([10, 20]) spans x ±5, z ±10 at y = 0, facing up, with the given colour.
#[test]
fn ground_bounds_and_orientation() {
    let color = hex("#336699");
    let g = ground([10.0, 20.0], color).expect("valid ground");
    let b = g.bounds();
    bounds_eq(b.min, [-5.0, 0.0, -10.0], "ground min");
    bounds_eq(b.max, [5.0, 0.0, 10.0], "ground max");
    assert_eq!(g.base_color(), color);
    let pos = g.positions();
    for tri in g.indices().as_chunks::<3>().0.iter() {
        let [a, b, c] = tri.map(|i| pos[i as usize]);
        let n = (b - a).cross(c - a);
        assert!(n.y > 0.0, "ground triangles must face +Y (CCW from above)");
    }
    for n in g.normals() {
        assert!((n.y - 1.0).abs() < 1e-5, "ground normal {n:?}");
    }
    let parts = vec![("ground".to_owned(), g)];
    for (x, z) in [(0.0, 0.0), (4.9, 9.9), (-4.9, -9.9)] {
        assert_hit(&parts, [x, 1.0, z], [x, -1.0, z], 1.0, "ground");
    }
    assert_clear(&parts, [5.1, 1.0, 0.0], [5.1, -1.0, 0.0]);
    assert_clear(&parts, [0.0, 1.0, 10.1], [0.0, -1.0, 10.1]);
}

// AC6 (scope): invalid ground sizes.
#[test]
fn invalid_ground_sizes_are_rejected() {
    let color = hex("#7d8a6a");
    for size in [
        [0.0, 10.0],
        [10.0, -1.0],
        [f32::NAN, 10.0],
        [10.0, f32::INFINITY],
    ] {
        let err = ground(size, color).expect_err("invalid ground size");
        assert!(
            matches!(err, GeneratorError::InvalidSize { .. }),
            "size {size:?}: {err:?}"
        );
    }
}

// ---------------------------------------------------------------- colours (scope)

// Scope: default options and colours converted from the issue's hex values.
#[test]
fn default_room_options() {
    let o = RoomOptions::default();
    assert_eq!(o.wall_thickness_m, 0.1);
    assert!(!o.ceiling);
    assert_eq!(o.floor_color, hex("#8a8a84"));
    assert_eq!(o.wall_color, hex("#c9c4b8"));
    assert_eq!(o.ceiling_color, hex("#d9d6cf"));
}

// Scope: parts carry the colours from the options.
#[test]
fn parts_use_option_colours() {
    let opts = RoomOptions {
        ceiling: true,
        floor_color: hex("#102030"),
        wall_color: hex("#405060"),
        ceiling_color: hex("#708090"),
        ..RoomOptions::default()
    };
    let parts = room(SIZE, &[south_door()], &opts).expect("valid room");
    assert_eq!(part(&parts, "floor").base_color(), opts.floor_color);
    for name in &WALL_NAMES[1..] {
        assert_eq!(part(&parts, name).base_color(), opts.wall_color, "{name}");
    }
    assert_eq!(part(&parts, "ceiling").base_color(), opts.ceiling_color);
}

// ---------------------------------------------------------------- criterion 7

fn names(parts: &[(String, Mesh)]) -> Vec<&str> {
    parts.iter().map(|(n, _)| n.as_str()).collect()
}

// AC7 (pinned): fixed part order, one mesh per name, independent of openings.
#[test]
fn part_names_and_order() {
    let parts = plain_room(&RoomOptions::default());
    assert_eq!(names(&parts), WALL_NAMES);
    let with_openings = room(
        SIZE,
        &[south_door(), north_window()],
        &RoomOptions {
            ceiling: true,
            ..RoomOptions::default()
        },
    )
    .expect("valid room");
    let mut expected = WALL_NAMES.to_vec();
    expected.push("ceiling");
    assert_eq!(names(&with_openings), expected);
}

// AC7: repeated calls give identical parts and meshes (bit-exact).
#[test]
fn output_is_deterministic() {
    let openings = [
        south_door(),
        north_window(),
        opening(Wall::East, OpeningKind::Window, 1.0, 0.8, 1.0),
    ];
    let opts = RoomOptions {
        ceiling: true,
        ..RoomOptions::default()
    };
    let a = room(SIZE, &openings, &opts).expect("valid room");
    let b = room(SIZE, &openings, &opts).expect("valid room");
    assert_eq!(a.len(), b.len());
    for ((na, ma), (nb, mb)) in a.iter().zip(&b) {
        assert_eq!(na, nb);
        let bits = |m: &Mesh| -> Vec<[u32; 3]> {
            m.positions()
                .iter()
                .chain(m.normals())
                .map(|v| v.to_array().map(f32::to_bits))
                .collect()
        };
        assert_eq!(bits(ma), bits(mb), "{na} vertices differ");
        assert_eq!(ma.indices(), mb.indices(), "{na} indices differ");
        assert_eq!(ma, mb);
    }
    let g1 = ground([10.0, 20.0], hex("#7d8a6a")).expect("valid ground");
    let g2 = ground([10.0, 20.0], hex("#7d8a6a")).expect("valid ground");
    assert_eq!(g1, g2);
}

// Issue #121, AC1: room part names map to their roles; every other name is `Object`.
#[test]
fn room_part_role_maps_part_names() {
    let table = [
        ("wall_north", NodeRole::Wall(Wall::North)),
        ("wall_south", NodeRole::Wall(Wall::South)),
        ("wall_east", NodeRole::Wall(Wall::East)),
        ("wall_west", NodeRole::Wall(Wall::West)),
        ("ceiling", NodeRole::Ceiling),
        ("floor", NodeRole::Object),
        ("mesh", NodeRole::Object),
        ("", NodeRole::Object),
        ("wall_up", NodeRole::Object),
    ];
    for (part, role) in table {
        assert_eq!(room_part_role(part), role, "part {part:?}");
    }
}
