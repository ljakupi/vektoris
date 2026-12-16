//! #25 AC5–AC7: collision world geometry, rays, inside tests and nearest surface.
//!
//! Expected values by hand: a 1 × 1 × 1 box with its ground point at (2, 0, 0) spans
//! x ∈ [1.5, 2.5], y ∈ [0, 1], z ∈ [−0.5, 0.5]. A `room([4, 2.5, 3])` at the origin with
//! the default 0.1 m walls has its interior x ∈ [−2, 2], y ∈ [0, 2.5], z ∈ [−1.5, 1.5];
//! the north wall slab spans z ∈ [−1.6, −1.5], y ∈ [0, 2.5].

mod common;

use common::TestScene;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::transform::Transform;
use vektoris_scene::{Primitive, Scene, primitive_mesh};
use vektoris_validate::{
    CollisionWorld, Hit, ObjectGeometry, ObjectKind, SceneObject, ValidationContext,
};

const EPS_BOUNDS: f32 = 1e-5;
const EPS_DIST: f32 = 1e-4;

fn all(_: &ObjectGeometry) -> bool {
    true
}

fn world_of(ts: &TestScene) -> CollisionWorld {
    let input = ts.input(&[]);
    CollisionWorld::new(input.scene, &input.objects)
}

/// The AC5 box: `crate`, 1 × 1 × 1, ground point (2, 0, 0), yaw 0.
fn box_scene() -> TestScene {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    ts.add_box(
        "crate",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [2.0, 0.0, 0.0],
        0.0,
    );
    ts
}

fn room_scene() -> TestScene {
    let mut ts = TestScene::new([0.0, 1.5, 1.0], [0.0, 1.0, -1.0]);
    ts.add_room("room", [4.0, 2.5, 3.0], [0.0, 0.0, 0.0]);
    ts
}

fn assert_vec3_near(actual: Vec3, expected: [f32; 3], eps: f32, what: &str) {
    assert!(
        actual.abs_diff_eq(Vec3::from_array(expected), eps),
        "{what}: {actual:?} vs {expected:?}"
    );
}

fn assert_hit(hit: Option<Hit>, object_id: &str, part: &str, distance_m: f32) {
    let hit = hit.unwrap_or_else(|| panic!("expected a hit on {object_id}"));
    assert_eq!(hit.object_id, object_id);
    assert_eq!(hit.part, part);
    assert!(
        (hit.distance_m - distance_m).abs() <= EPS_DIST,
        "distance {} vs {distance_m}",
        hit.distance_m
    );
}

fn pair(object: &str, part: &str) -> (String, String) {
    (object.to_owned(), part.to_owned())
}

// AC5: box bounds and its single part "{id}/mesh".
#[test]
fn box_object_has_expected_bounds_and_one_part() {
    let world = world_of(&box_scene());
    assert_eq!(world.objects().len(), 1);
    let g = world.object("crate").expect("crate in the world");
    assert_eq!(g.id, "crate");
    assert_eq!(g.kind, ObjectKind::Prop);
    let bounds = g.bounds.expect("box has bounds");
    assert_vec3_near(bounds.min, [1.5, 0.0, -0.5], EPS_BOUNDS, "object min");
    assert_vec3_near(bounds.max, [2.5, 1.0, 0.5], EPS_BOUNDS, "object max");

    assert_eq!(g.parts.len(), 1);
    let part = &g.parts[0];
    assert_eq!(part.name(), "crate/mesh");
    assert_vec3_near(part.bounds().min, [1.5, 0.0, -0.5], EPS_BOUNDS, "part min");
    assert_vec3_near(part.bounds().max, [2.5, 1.0, 0.5], EPS_BOUNDS, "part max");
    assert!(!part.vertices().is_empty());
    for v in part.vertices() {
        assert!(
            (1.5 - EPS_BOUNDS..=2.5 + EPS_BOUNDS).contains(&v.x)
                && (-EPS_BOUNDS..=1.0 + EPS_BOUNDS).contains(&v.y)
                && (-0.5 - EPS_BOUNDS..=0.5 + EPS_BOUNDS).contains(&v.z),
            "vertex {v:?} is not in world space"
        );
    }
    assert!(world.object("ghost").is_none());
}

// AC5: yaw 90° turns a 2 × 1 × 1 box so that it spans 1 m in x and 2 m in z.
#[test]
fn yawed_box_bounds_are_in_world_space() {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    ts.add_box(
        "bench",
        ObjectKind::Prop,
        [2.0, 1.0, 1.0],
        [2.0, 0.0, 0.0],
        90.0,
    );
    let world = world_of(&ts);
    let bounds = world
        .object("bench")
        .and_then(|g| g.bounds)
        .expect("bench bounds");
    assert_vec3_near(bounds.min, [1.5, 0.0, -1.0], EPS_BOUNDS, "min");
    assert_vec3_near(bounds.max, [2.5, 1.0, 1.0], EPS_BOUNDS, "max");
}

// AC5: a room has five parts in generator order.
#[test]
fn room_has_five_named_parts_in_order() {
    let world = world_of(&room_scene());
    let g = world.object("room").expect("room in the world");
    assert_eq!(g.kind, ObjectKind::Room);
    let names: Vec<&str> = g.parts.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "room/floor",
            "room/wall_north",
            "room/wall_south",
            "room/wall_east",
            "room/wall_west"
        ]
    );
}

// AC5: hidden nodes contribute no parts.
#[test]
fn hidden_nodes_contribute_no_parts() {
    let mut ts = box_scene();
    let hidden = ts.add_box(
        "ghost_box",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [-2.0, 0.0, 0.0],
        0.0,
    );
    ts.scene_mut().node_mut(hidden).visible = false;
    let mut room_ts = room_scene();
    let wall = room_ts
        .scene_mut()
        .find_node("room/wall_north")
        .expect("north wall node");
    room_ts.scene_mut().node_mut(wall).visible = false;

    let world = world_of(&ts);
    let ghost = world
        .object("ghost_box")
        .expect("hidden object is still listed");
    assert!(ghost.parts.is_empty());
    assert!(ghost.bounds.is_none());
    assert_eq!(world.object("crate").map(|g| g.parts.len()), Some(1));

    let room_world = world_of(&room_ts);
    let names: Vec<&str> = room_world
        .object("room")
        .expect("room")
        .parts
        .iter()
        .map(|p| p.name())
        .collect();
    assert_eq!(
        names,
        [
            "room/floor",
            "room/wall_south",
            "room/wall_east",
            "room/wall_west"
        ]
    );
}

// AC6: a ray from (2, 0.5, 5) along −Z hits the box front face z = 0.5 at 4.5 m.
#[test]
fn ray_hits_box_front_face() {
    let world = world_of(&box_scene());
    let hit = world.cast_ray(Vec3::new(2.0, 0.5, 5.0), Vec3::NEG_Z, 100.0, &all);
    assert_hit(hit, "crate", "crate/mesh", 4.5);
    // The direction is normalised internally.
    let hit = world.cast_ray(
        Vec3::new(2.0, 0.5, 5.0),
        Vec3::new(0.0, 0.0, -3.0),
        100.0,
        &all,
    );
    assert_hit(hit, "crate", "crate/mesh", 4.5);
    // Beyond max_m there is no hit.
    assert!(
        world
            .cast_ray(Vec3::new(2.0, 0.5, 5.0), Vec3::NEG_Z, 4.0, &all)
            .is_none()
    );
}

// AC6: a filter that excludes the box gives no hit.
#[test]
fn ray_filter_excludes_objects() {
    let world = world_of(&box_scene());
    let hit = world.cast_ray(
        Vec3::new(2.0, 0.5, 5.0),
        Vec3::NEG_Z,
        100.0,
        &|g: &ObjectGeometry| g.id != "crate",
    );
    assert!(hit.is_none());
}

// AC6: of two boxes on the same ray the nearer one is returned (here the one with the
// larger ID, so ID order cannot fake the answer).
#[test]
fn ray_returns_the_nearer_of_two_boxes() {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    ts.add_box(
        "a_far",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, -6.0],
        0.0,
    );
    ts.add_box(
        "b_near",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, -2.0],
        0.0,
    );
    let world = world_of(&ts);
    // b_near front face at z = -1.5: 5 - (-1.5) = 6.5 m.
    let hit = world.cast_ray(Vec3::new(0.0, 0.5, 5.0), Vec3::NEG_Z, 100.0, &all);
    assert_hit(hit, "b_near", "b_near/mesh", 6.5);
    // Without b_near the ray reaches a_far's front face at z = -5.5: 10.5 m.
    let hit = world.cast_ray(
        Vec3::new(0.0, 0.5, 5.0),
        Vec3::NEG_Z,
        100.0,
        &|g: &ObjectGeometry| g.id != "b_near",
    );
    assert_hit(hit, "a_far", "a_far/mesh", 10.5);
}

// AC6 (Scope: ties go to the smaller object ID): two identical boxes at the same place.
#[test]
fn ray_tie_goes_to_the_smaller_object_id() {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    ts.add_box(
        "twin_b",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0],
        0.0,
    );
    ts.add_box(
        "twin_a",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0],
        0.0,
    );
    let world = world_of(&ts);
    let hit = world.cast_ray(Vec3::new(0.0, 0.5, 5.0), Vec3::NEG_Z, 100.0, &all);
    assert_hit(hit, "twin_a", "twin_a/mesh", 4.5);
}

// AC6: a zero direction gives None.
#[test]
fn zero_direction_ray_gives_none() {
    let world = world_of(&box_scene());
    assert!(
        world
            .cast_ray(Vec3::new(2.0, 0.5, 5.0), Vec3::ZERO, 100.0, &all)
            .is_none()
    );
}

// AC7: inside and outside the box.
#[test]
fn box_contains_its_centre_but_not_a_point_above() {
    let world = world_of(&box_scene());
    assert_eq!(
        world.parts_containing(Vec3::new(2.0, 0.5, 0.0), &all),
        vec![pair("crate", "crate/mesh")]
    );
    assert!(
        world
            .parts_containing(Vec3::new(2.0, 1.5, 0.0), &all)
            .is_empty()
    );
    // The filter applies to inside tests as well.
    assert!(
        world
            .parts_containing(Vec3::new(2.0, 0.5, 0.0), &|g: &ObjectGeometry| g.id
                != "crate")
            .is_empty()
    );
}

// AC7: the room interior is inside no part; a point in the north wall slab is inside it.
#[test]
fn room_interior_is_empty_and_wall_slab_is_solid() {
    let world = world_of(&room_scene());
    assert!(
        world
            .parts_containing(Vec3::new(0.0, 1.25, 0.0), &all)
            .is_empty()
    );
    assert_eq!(
        world.parts_containing(Vec3::new(0.0, 1.25, -1.55), &all),
        vec![pair("room", "room/wall_north")]
    );
}

// AC7: a box under a mirrored node (scale (-1, 1, 1)) gives the same answers.
#[test]
fn mirrored_box_gives_the_same_inside_answers() {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    let scene: &mut Scene = ts.scene_mut();
    let mirror = scene
        .add_node(
            "mirror",
            None,
            Transform::new(Vec3::ZERO, Quat::IDENTITY, Vec3::new(-1.0, 1.0, 1.0)),
            None,
        )
        .expect("mirror node");
    // Local x = -2 under the mirror lands at world x = 2, like the AC5 box.
    let group = scene
        .add_node(
            "flipped",
            Some(mirror),
            Transform::from_translation(Vec3::new(-2.0, 0.0, 0.0)),
            None,
        )
        .expect("group node");
    let mesh = scene.add_mesh(
        primitive_mesh(
            Primitive::Box,
            Vec3::ONE,
            vektoris_core::color::LinearRgb {
                r: 0.5,
                g: 0.5,
                b: 0.5,
            },
        )
        .expect("box mesh"),
    );
    scene
        .add_node("flipped/mesh", Some(group), Transform::IDENTITY, Some(mesh))
        .expect("mesh node");
    let objects = vec![SceneObject {
        id: "flipped".to_owned(),
        node: group,
        kind: ObjectKind::Prop,
        scale: 1.0,
        catalog: None,
    }];
    let world = CollisionWorld::new(scene, &objects);

    let g = world.object("flipped").expect("flipped object");
    let bounds = g.bounds.expect("bounds");
    assert_vec3_near(bounds.min, [1.5, 0.0, -0.5], EPS_BOUNDS, "min");
    assert_vec3_near(bounds.max, [2.5, 1.0, 0.5], EPS_BOUNDS, "max");
    assert!(g.parts[0].is_closed());
    assert_eq!(
        world.parts_containing(Vec3::new(2.0, 0.5, 0.0), &all),
        vec![pair("flipped", "flipped/mesh")]
    );
    assert_eq!(
        world.parts_containing(Vec3::new(2.4, 0.9, 0.4), &all),
        vec![pair("flipped", "flipped/mesh")]
    );
    assert!(
        world
            .parts_containing(Vec3::new(2.0, 1.5, 0.0), &all)
            .is_empty()
    );
    assert!(
        world
            .parts_containing(Vec3::new(2.6, 0.5, 0.0), &all)
            .is_empty()
    );
}

// AC7: box and room parts are closed; a ground plane is open and contains nothing.
#[test]
fn closed_and_open_parts() {
    let box_world = world_of(&box_scene());
    let part = &box_world.object("crate").expect("crate").parts[0];
    assert!(part.has_shape());
    assert!(part.is_closed());

    let room_world = world_of(&room_scene());
    for part in &room_world.object("room").expect("room").parts {
        assert!(part.has_shape(), "{} has a shape", part.name());
        assert!(part.is_closed(), "{} is closed", part.name());
    }

    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.0, 0.0]);
    ts.add_ground("ground", [10.0, 10.0]);
    let ground_world = world_of(&ts);
    let ground = ground_world.object("ground").expect("ground");
    assert_eq!(ground.kind, ObjectKind::Ground);
    assert_eq!(ground.parts.len(), 1);
    assert_eq!(ground.parts[0].name(), "ground/mesh");
    assert!(ground.parts[0].has_shape());
    assert!(!ground.parts[0].is_closed());
    assert!(
        ground_world
            .parts_containing(Vec3::new(0.0, -1.0, 0.0), &all)
            .is_empty()
    );
    // Rays still use open parts: straight down onto the plane from 3 m.
    let hit = ground_world.cast_ray(Vec3::new(1.0, 3.0, 1.0), Vec3::NEG_Y, 100.0, &all);
    assert_hit(hit, "ground", "ground/mesh", 3.0);
}

// AC7: nearest surface from (2, 0.5, 2) is the box front face z = 0.5, 1.5 m away.
#[test]
fn nearest_surface_distance_to_box() {
    let world = world_of(&box_scene());
    let hit = world.nearest_surface(Vec3::new(2.0, 0.5, 2.0), &all);
    assert_hit(hit, "crate", "crate/mesh", 1.5);
    assert!(
        world
            .nearest_surface(Vec3::new(2.0, 0.5, 2.0), &|g: &ObjectGeometry| g.id
                != "crate")
            .is_none()
    );
}

// AC5/AC7 via the context: ValidationContext builds the same world once.
#[test]
fn context_world_matches_a_direct_world() {
    let ts = box_scene();
    let ctx = ValidationContext::new(ts.input(&["crate"])).expect("valid input");
    let bounds = ctx
        .world()
        .object("crate")
        .and_then(|g| g.bounds)
        .expect("bounds");
    assert_vec3_near(bounds.min, [1.5, 0.0, -0.5], EPS_BOUNDS, "min");
    assert_vec3_near(bounds.max, [2.5, 1.0, 0.5], EPS_BOUNDS, "max");
}

// ---------------------------------------------------------------------------------------
// #152: vertical rays hit the edges of triangles
// ---------------------------------------------------------------------------------------

/// Half the size of the #152 test quad in x and z.
const QUAD_HALF_M: [f32; 2] = [0.5, 0.25];

/// Height of the test quad's plane at `(dx, dz)` from its centre: `0.75 + slope · dx`.
fn quad_height(slope: f32, dx: f32) -> f32 {
    0.75 + slope * dx
}

/// A world with one object, `quad`: two triangles that share the diagonal from
/// `(-0.5, -0.25)` to `(0.5, 0.25)`, seen from the centre `(x, z)`.
fn quad_world([cx, cz]: [f32; 2], slope: f32) -> CollisionWorld {
    let [hx, hz] = QUAD_HALF_M;
    let corners = [[-hx, -hz], [-hx, hz], [hx, hz], [hx, -hz]]
        .map(|[dx, dz]| Vec3::new(cx + dx, quad_height(slope, dx), cz + dz));
    let grey = vektoris_core::color::LinearRgb {
        r: 0.5,
        g: 0.5,
        b: 0.5,
    };
    let mesh = vektoris_core::mesh::Mesh::new(corners.to_vec(), vec![0, 1, 2, 0, 2, 3], grey)
        .expect("quad");
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    let scene = ts.scene_mut();
    let mesh = scene.add_mesh(mesh);
    let node = scene
        .add_node("quad", None, Transform::IDENTITY, Some(mesh))
        .expect("quad node");
    let object = SceneObject {
        id: "quad".to_owned(),
        node,
        kind: ObjectKind::Prop,
        scale: 1.0,
        catalog: None,
    };
    CollisionWorld::new(scene, &[object])
}

// #152 AC1: a vertical ray, up or down, hits a quad of two triangles on the shared diagonal,
// on every outer edge and at every corner, and hits nothing 1 mm outside. All positions are
// multiples of 1/32 m, so they lie exactly on the edges, also as f32 and 50 m from the origin
// (30² + 40² = 50²). A level quad and a sloped one, as supports have both. The ground-contact
// rays are over 1000 m long, its other rays much shorter, so both lengths are tested.
#[test]
fn vertical_rays_hit_the_edges_of_triangles() {
    let [hx, hz] = QUAD_HALF_M;
    let mut on_edge: Vec<(&str, [f32; 2])> = Vec::new();
    let mut outside: Vec<[f32; 2]> = Vec::new();
    for i in -7..=7_i8 {
        let f = f32::from(i) / 8.0;
        on_edge.push(("diagonal", [f * hx, f * hz]));
        for side in [-1.0, 1.0] {
            on_edge.push(("edge along z", [side * hx, f * hz]));
            on_edge.push(("edge along x", [f * hx, side * hz]));
            outside.push([side * (hx + 0.001), f * hz]);
            outside.push([f * hx, side * (hz + 0.001)]);
        }
    }
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            on_edge.push(("corner", [sx * hx, sz * hz]));
            outside.push([sx * (hx + 0.001), sz * hz]);
            outside.push([sx * hx, sz * (hz + 0.001)]);
            outside.push([sx * (hx + 0.001), sz * (hz + 0.001)]);
        }
    }

    let (mut rays, mut missed, mut false_hits) = (0, Vec::new(), Vec::new());
    for slope in [0.0, 0.5] {
        for [cx, cz] in [[0.0, 0.0], [30.0, -40.0]] {
            let world = quad_world([cx, cz], slope);
            for away in [0.05, 0.5, 5.0] {
                for direction in [Vec3::NEG_Y, Vec3::Y] {
                    for max_m in [away + 0.25, away + 1000.0] {
                        let cast = |[dx, dz]: [f32; 2]| {
                            let on_plane = Vec3::new(cx + dx, quad_height(slope, dx), cz + dz);
                            world.cast_ray(on_plane - direction * away, direction, max_m, &all)
                        };
                        let ray = format!(
                            "slope {slope}, centre ({cx}, {cz}), from {away} m, \
                             direction y {}, length {max_m}",
                            direction.y
                        );
                        for &(what, at) in &on_edge {
                            rays += 1;
                            let hit = cast(at);
                            if !hit.is_some_and(|h| (h.distance_m - away).abs() <= EPS_DIST) {
                                missed.push(format!("{what} {at:?}: {ray}"));
                            }
                        }
                        for &at in &outside {
                            if let Some(hit) = cast(at) {
                                false_hits.push(format!("{at:?}: {ray}: {hit:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        false_hits.is_empty(),
        "{} hits 1 mm outside, for example:\n{}",
        false_hits.len(),
        false_hits[..false_hits.len().min(10)].join("\n")
    );
    let count = |what: &str| missed.iter().filter(|m| m.starts_with(what)).count();
    let examples: Vec<&str> = missed.iter().step_by(101).map(String::as_str).collect();
    assert!(
        missed.is_empty(),
        "{} of {rays} rays on an edge miss the quad (diagonal {}, outer edges {}, corners {}), \
         for example:\n{}",
        missed.len(),
        count("diagonal"),
        count("edge"),
        count("corner"),
        examples.join("\n")
    );
}
