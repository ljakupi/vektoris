//! Flat and clay mesh pass with depth and lighting (issue #8, AC1–AC8).
//!
//! Acceptance is analytic: pixel probes at points projected with `Camera::project`,
//! silhouette bounds against projected cube corners, and colours computed by hand from
//! the shading formula `base * (ambient + Σ max(0, dot(n, -dir)) * color * intensity)`.
//! These tests need a GPU; they run on the development machine (Apple Silicon, Metal).

use vektoris_camera::{Camera, Lens};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{Quat, Vec2, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_render::{CLAY_COLOR, GpuContext, RenderError, RenderSettings, Renderer, Shading};
use vektoris_scene::{DirectionalLight, Lights, Scene};

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

fn context() -> GpuContext {
    GpuContext::new().expect("headless GPU context on the development machine")
}

fn renderer(ctx: &GpuContext) -> Renderer {
    Renderer::new(ctx).expect("renderer pipelines")
}

const WHITE: LinearRgb = LinearRgb {
    r: 1.0,
    g: 1.0,
    b: 1.0,
};
const RED: LinearRgb = LinearRgb {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};
const GREEN: LinearRgb = LinearRgb {
    r: 0.0,
    g: 1.0,
    b: 0.0,
};
const BLUE: LinearRgb = LinearRgb {
    r: 0.0,
    g: 0.0,
    b: 1.0,
};
const BLACK: Srgb8 = Srgb8 { r: 0, g: 0, b: 0 };

/// Axis-aligned cube with edge `edge_m`, centred at the origin, built from the **8 shared
/// corners** (so `Mesh::new` gives diagonal smooth normals; only face normals light a face
/// uniformly), counter-clockwise outward-facing triangles.
fn cube(edge_m: f32, color: LinearRgb) -> Mesh {
    let h = edge_m * 0.5;
    // Corner index: bit 2 = +x, bit 1 = +y, bit 0 = +z.
    let positions: Vec<Vec3> = (0..8u32)
        .map(|i| {
            let s = |bit: u32| if i & bit != 0 { h } else { -h };
            Vec3::new(s(4), s(2), s(1))
        })
        .collect();
    let index_of = |p: Vec3| -> u32 {
        u32::from(p.x > 0.0) * 4 + u32::from(p.y > 0.0) * 2 + u32::from(p.z > 0.0)
    };
    // (normal, u, v) with u × v = normal, so the quad (-u-v, +u-v, +u+v, -u+v) is CCW
    // seen from outside.
    let faces = [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::Y, Vec3::X),
    ];
    let mut indices = Vec::new();
    for (n, u, v) in faces {
        assert_eq!(u.cross(v), n, "face basis must be right-handed");
        let q = [
            (n - u - v) * h,
            (n + u - v) * h,
            (n + u + v) * h,
            (n - u + v) * h,
        ]
        .map(index_of);
        indices.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    }
    Mesh::new(positions, indices, color).expect("valid cube mesh")
}

/// Ambient `ambient` (grey) and one white directional light of `intensity` travelling
/// along `direction`.
fn lights(ambient: f32, direction: Vec3, intensity: f32) -> Lights {
    Lights {
        ambient: LinearRgb {
            r: ambient,
            g: ambient,
            b: ambient,
        },
        directional: vec![DirectionalLight {
            direction: direction.normalize(),
            color: WHITE,
            intensity,
        }],
    }
}

fn look_at(position: [f32; 3], target: [f32; 3]) -> Camera {
    Camera::look_at(Vec3::from(position), Vec3::from(target), Lens::default())
        .expect("valid look-at camera")
}

fn add_mesh_at(scene: &mut Scene, name: &str, mesh: Mesh, translation: Vec3) {
    let id = scene.add_mesh(mesh);
    scene
        .add_node(
            name,
            None,
            Transform::from_translation(translation),
            Some(id),
        )
        .expect("root node with a known mesh");
}

fn settings(width_px: u32, height_px: u32, shading: Shading) -> RenderSettings {
    RenderSettings {
        width_px,
        height_px,
        shading,
    }
}

/// RGB of the pixel that contains the image point `p` (pixel `(i, j)` covers
/// `[i, i+1) × [j, j+1)`).
fn rgb_at(image: &image::RgbaImage, p: Vec2) -> [u8; 3] {
    assert!(
        p.x >= 0.0 && p.y >= 0.0,
        "probe point {p} lies outside the image"
    );
    let (x, y) = (p.x.floor() as u32, p.y.floor() as u32);
    assert!(
        x < image.width() && y < image.height(),
        "probe point {p} lies outside the {}x{} image",
        image.width(),
        image.height()
    );
    let px = image.get_pixel(x, y).0;
    [px[0], px[1], px[2]]
}

fn assert_rgb_near(got: [u8; 3], want: [u8; 3], tol: u8, what: &str) {
    for c in 0..3 {
        assert!(
            got[c].abs_diff(want[c]) <= tol,
            "{what}: got {got:?}, expected {want:?} ±{tol} (channel {c})"
        );
    }
}

fn project(camera: &Camera, point: Vec3, s: &RenderSettings) -> Vec2 {
    camera
        .project(point, s.width_px, s.height_px)
        .expect("probe point in front of the camera")
        .pixel
}

/// Distance from `p` to the segment `a`–`b`.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

/// Projects the centre of the cube face with outward `normal` (cube edge `edge_m`, centred
/// at `centre`) and checks that the probe is at least `min_px` from every projected face
/// edge (MSAA blends edges; the issue asks for ≥ 3 px).
fn face_probe(
    camera: &Camera,
    s: &RenderSettings,
    centre: Vec3,
    edge_m: f32,
    normal: Vec3,
    min_px: f32,
) -> Vec2 {
    let h = edge_m * 0.5;
    let (u, v) = (
        normal.any_orthonormal_pair().0,
        normal.any_orthonormal_pair().1,
    );
    let corners = [
        (normal - u - v) * h,
        (normal + u - v) * h,
        (normal + u + v) * h,
        (normal - u + v) * h,
    ]
    .map(|c| project(camera, centre + c, s));
    let probe = project(camera, centre + normal * h, s);
    // The probed pixel's area is within √2 px of the projected point.
    for i in 0..4 {
        let d = segment_distance(probe, corners[i], corners[(i + 1) % 4]);
        assert!(
            d >= min_px + std::f32::consts::SQRT_2,
            "test setup: probe {probe} for face {normal} is only {d} px from an edge"
        );
    }
    probe
}

/// Bounding box `[min, max]` of projected points.
fn projected_bounds(camera: &Camera, s: &RenderSettings, points: &[Vec3]) -> (Vec2, Vec2) {
    points.iter().map(|&p| project(camera, p, s)).fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(p), hi.max(p)),
    )
}

fn cube_corners(centre: Vec3, edge_m: f32) -> Vec<Vec3> {
    let h = edge_m * 0.5;
    (0..8u32)
        .map(|i| {
            let s = |bit: u32| if i & bit != 0 { h } else { -h };
            centre + Vec3::new(s(4), s(2), s(1))
        })
        .collect()
}

fn differs_from(px: [u8; 3], bg: Srgb8, tol: u8) -> bool {
    px[0].abs_diff(bg.r) > tol || px[1].abs_diff(bg.g) > tol || px[2].abs_diff(bg.b) > tol
}

/// Scene for AC4/AC5: one cube of edge 1 m at the origin seen from `(2.5, 2.0, 4.0)`
/// (top, +X and +Z faces visible), ambient 0.2 and a light of intensity 0.8 along −Y.
fn lit_cube_scene(color: LinearRgb) -> Scene {
    let mut scene = Scene::new(look_at([2.5, 2.0, 4.0], [0.0, 0.0, 0.0]));
    scene.background = BLACK;
    scene.lights = lights(0.2, Vec3::NEG_Y, 0.8);
    add_mesh_at(&mut scene, "cube", cube(1.0, color), Vec3::ZERO);
    scene
}

/// Probes of the top (+Y) face and the two visible side faces (+X, +Z) of the lit cube.
fn lit_cube_probes(scene: &Scene, s: &RenderSettings) -> [(Vec2, &'static str); 3] {
    let cam = &scene.camera;
    [
        (
            face_probe(cam, s, Vec3::ZERO, 1.0, Vec3::Y, 3.0),
            "top face (+Y)",
        ),
        (
            face_probe(cam, s, Vec3::ZERO, 1.0, Vec3::X, 3.0),
            "side face (+X)",
        ),
        (
            face_probe(cam, s, Vec3::ZERO, 1.0, Vec3::Z, 3.0),
            "side face (+Z)",
        ),
    ]
}

// ---------------------------------------------------------------------------------------
// Pipeline creation (wgpu-headless skill: create every pipeline so shader errors fail fast)
// ---------------------------------------------------------------------------------------

// Scope: Renderer::new compiles the WGSL and creates the pipelines without error.
#[test]
fn renderer_new_creates_pipelines() {
    let ctx = context();
    Renderer::new(&ctx).expect("Renderer::new should create the previz pipelines");
}

// ---------------------------------------------------------------------------------------
// AC1: empty scene → every pixel is the background colour (±1)
// ---------------------------------------------------------------------------------------

// AC1: an empty scene renders every pixel as `Scene::background` (±1), both shadings.
#[test]
fn ac1_empty_scene_is_background_everywhere() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([0.0, 1.0, 5.0], [0.0, 0.0, 0.0]));
    scene.background = Srgb8 {
        r: 0x33,
        g: 0x66,
        b: 0x99,
    };
    for shading in [Shading::Flat, Shading::Clay] {
        let s = settings(96, 64, shading);
        let image = r.render(&ctx, &scene, &s).expect("render empty scene");
        assert_eq!(image.dimensions(), (96, 64));
        for (x, y, px) in image.enumerate_pixels() {
            assert_rgb_near(
                [px.0[0], px.0[1], px.0[2]],
                [0x33, 0x66, 0x99],
                1,
                &format!("{shading:?}: pixel ({x}, {y})"),
            );
            assert_eq!(px.0[3], 255, "{shading:?}: alpha at ({x}, {y})");
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC2: silhouette of a unit cube matches its projected corners within 1.5 px
// ---------------------------------------------------------------------------------------

// AC2: unit cube at the origin from look_at([2.5, 2, 4], origin) at 320×240: the bounding
// box of non-background pixels equals the bounding box of the 8 projected corners ±1.5 px.
#[test]
fn ac2_unit_cube_silhouette_matches_projected_corners() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([2.5, 2.0, 4.0], [0.0, 0.0, 0.0]));
    scene.background = BLACK;
    add_mesh_at(&mut scene, "cube", cube(1.0, WHITE), Vec3::ZERO);
    let s = settings(320, 240, Shading::Flat);
    let image = r.render(&ctx, &scene, &s).expect("render cube");
    assert_eq!(image.dimensions(), (320, 240));

    let mut lo = (u32::MAX, u32::MAX);
    let mut hi = (0u32, 0u32);
    let mut covered = 0usize;
    for (x, y, px) in image.enumerate_pixels() {
        if differs_from([px.0[0], px.0[1], px.0[2]], BLACK, 2) {
            covered += 1;
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
    }
    assert!(covered > 0, "the cube must cover some pixels");
    // Pixel (i, j) covers [i, i+1) × [j, j+1): the covered area is [lo, hi + 1].
    let got_lo = Vec2::new(lo.0 as f32, lo.1 as f32);
    let got_hi = Vec2::new(hi.0 as f32 + 1.0, hi.1 as f32 + 1.0);
    let (want_lo, want_hi) = projected_bounds(&scene.camera, &s, &cube_corners(Vec3::ZERO, 1.0));
    for (side, got, want) in [
        ("left", got_lo.x, want_lo.x),
        ("top", got_lo.y, want_lo.y),
        ("right", got_hi.x, want_hi.x),
        ("bottom", got_hi.y, want_hi.y),
    ] {
        assert!(
            (got - want).abs() <= 1.5,
            "silhouette {side} edge at {got} px, projected corners give {want} px (±1.5); \
             rendered box {got_lo}..{got_hi}, projected {want_lo}..{want_hi}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC3: occlusion via the depth buffer
// ---------------------------------------------------------------------------------------

// AC3: red cube (edge 1) at z = 0 in front of a blue cube (edge 3) at z = −3, camera on the
// optical axis. The blue cube is added *after* the red one, so only depth testing keeps the
// red cube in front. Centre = red's shaded colour; a pixel inside blue's projection but
// outside red's is blue-dominant.
#[test]
fn ac3_near_red_cube_occludes_far_blue_cube() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([0.0, 0.0, 5.0], [0.0, 0.0, 0.0]));
    scene.background = BLACK;
    // Light travelling along −Z: front faces (normal +Z) get ambient 0.2 + 0.8 = 1.0.
    scene.lights = lights(0.2, Vec3::NEG_Z, 0.8);
    add_mesh_at(&mut scene, "red", cube(1.0, RED), Vec3::ZERO);
    add_mesh_at(
        &mut scene,
        "blue",
        cube(3.0, BLUE),
        Vec3::new(0.0, 0.0, -3.0),
    );
    let s = settings(320, 240, Shading::Flat);
    let image = r.render(&ctx, &scene, &s).expect("render occlusion scene");
    let cam = &scene.camera;

    // Centre pixel: red front face, linear (1,0,0) * 1.0 → sRGB (255, 0, 0).
    let centre = Vec2::new(160.0, 120.0);
    assert_rgb_near(
        rgb_at(&image, centre),
        [255, 0, 0],
        2,
        "image centre (red cube front face)",
    );

    // Probe on the blue front face (z = −1.5), right of the red cube.
    let probe_world = Vec3::new(1.0, 0.0, -1.5);
    let probe = project(cam, probe_world, &s);
    let (red_lo, red_hi) = projected_bounds(cam, &s, &cube_corners(Vec3::ZERO, 1.0));
    assert!(
        probe.x >= red_hi.x + 3.0 || probe.x <= red_lo.x - 3.0,
        "test setup: probe {probe} must be ≥ 3 px outside the red cube {red_lo}..{red_hi}"
    );
    let blue_face = face_probe(cam, &s, Vec3::new(0.0, 0.0, -3.0), 3.0, Vec3::Z, 3.0);
    let (blue_lo, blue_hi) = projected_bounds(
        cam,
        &s,
        &[Vec3::new(-1.5, -1.5, -1.5), Vec3::new(1.5, 1.5, -1.5)],
    );
    assert!(
        probe.cmpge(blue_lo + 3.0).all() && probe.cmple(blue_hi - 3.0).all(),
        "test setup: probe {probe} must be ≥ 3 px inside the blue front face \
         {blue_lo}..{blue_hi} (centre {blue_face})"
    );
    let px = rgb_at(&image, probe);
    assert!(
        px[2] > px[0].saturating_add(50) && px[2] > px[1].saturating_add(50),
        "pixel {probe} inside the blue cube's projection should be blue-dominant, got {px:?}"
    );
    // Linear (0,0,1) * 1.0 → sRGB (0, 0, 255).
    assert_rgb_near(px, [0, 0, 255], 2, "blue cube front face");
}

// ---------------------------------------------------------------------------------------
// AC4: lighting formula, flat face normals, linear shading with sRGB output
// ---------------------------------------------------------------------------------------

// AC4: ambient 0.2 + light 0.8 along −Y on a white cube: top face linear 1.0 → sRGB 255,
// side faces (normal ⟂ light) linear 0.2 → sRGB 124, probed ≥ 3 px from every edge.
// The cube shares its 8 corners, so the top only reaches 1.0 with face normals.
#[test]
fn ac4_top_face_full_and_side_faces_ambient_only() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let scene = lit_cube_scene(WHITE);
    let s = settings(320, 240, Shading::Flat);
    let image = r.render(&ctx, &scene, &s).expect("render lit cube");
    let [top, side_x, side_z] = lit_cube_probes(&scene, &s);
    // 0.2 + max(0, dot(+Y, +Y)) * 0.8 = 1.0 → 255.
    assert_rgb_near(rgb_at(&image, top.0), [255, 255, 255], 2, top.1);
    // 0.2 + max(0, dot(+X/+Z, +Y)) * 0.8 = 0.2 → 1.055 * 0.2^(1/2.4) − 0.055 = 0.4845 → 124.
    for (p, what) in [side_x, side_z] {
        assert_rgb_near(rgb_at(&image, p), [124, 124, 124], 2, what);
    }
}

// ---------------------------------------------------------------------------------------
// AC5: clay ignores base colours, flat keeps them
// ---------------------------------------------------------------------------------------

// AC5: with Shading::Clay a red cube and a green cube render the same colour (±2) at the
// corresponding lit faces; that colour is CLAY_COLOR shaded by the formula.
#[test]
fn ac5_clay_renders_red_and_green_cubes_alike() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let s = settings(320, 240, Shading::Clay);
    let red = lit_cube_scene(RED);
    let green = lit_cube_scene(GREEN);
    let red_img = r.render(&ctx, &red, &s).expect("render red cube, clay");
    let green_img = r.render(&ctx, &green, &s).expect("render green cube, clay");

    let clay = LinearRgb::from(CLAY_COLOR);
    let side = LinearRgb {
        r: clay.r * 0.2,
        g: clay.g * 0.2,
        b: clay.b * 0.2,
    }
    .to_srgb8();
    let probes = lit_cube_probes(&red, &s);
    for (i, (p, what)) in probes.into_iter().enumerate() {
        let a = rgb_at(&red_img, p);
        let b = rgb_at(&green_img, p);
        assert_rgb_near(a, b, 2, &format!("clay {what}: red cube vs green cube"));
        // Top face is lit with factor 1.0 → exactly the clay colour; sides with 0.2.
        let want = if i == 0 { CLAY_COLOR } else { side };
        assert_rgb_near(
            a,
            [want.r, want.g, want.b],
            2,
            &format!("clay {what} of the red cube"),
        );
    }
}

// AC5: with Shading::Flat the same cubes render in their base colours.
#[test]
fn ac5_flat_renders_base_colours() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let s = settings(320, 240, Shading::Flat);
    for (color, top, side, name) in [
        (RED, [255, 0, 0], [124, 0, 0], "red"),
        (GREEN, [0, 255, 0], [0, 124, 0], "green"),
    ] {
        let scene = lit_cube_scene(color);
        let image = r.render(&ctx, &scene, &s).expect("render cube, flat");
        let [p_top, p_x, p_z] = lit_cube_probes(&scene, &s);
        assert_rgb_near(
            rgb_at(&image, p_top.0),
            top,
            2,
            &format!("{name} {}", p_top.1),
        );
        for (p, what) in [p_x, p_z] {
            assert_rgb_near(rgb_at(&image, p), side, 2, &format!("{name} {what}"));
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC6: determinism
// ---------------------------------------------------------------------------------------

// AC6: rendering the same scene twice gives byte-identical images (same renderer and a
// second renderer on the same context), for both shadings. The scene reuses one mesh at
// two nodes (exercising the per-render mesh cache) and has a rotated cube.
#[test]
fn ac6_rendering_twice_is_byte_identical() {
    let ctx = context();
    let mut r1 = renderer(&ctx);
    let mut r2 = renderer(&ctx);
    let mut scene = Scene::new(look_at([3.0, 2.5, 5.0], [0.0, 0.3, 0.0]));
    let shared = scene.add_mesh(cube(0.8, RED));
    for (name, x) in [("a", -1.2), ("b", 1.2)] {
        scene
            .add_node(
                name,
                None,
                Transform::from_translation(Vec3::new(x, 0.4, 0.0)),
                Some(shared),
            )
            .expect("node");
    }
    let tilted = scene.add_mesh(cube(1.0, BLUE));
    scene
        .add_node(
            "tilted",
            None,
            Transform::new(
                Vec3::new(0.0, 0.5, -1.5),
                Quat::from_rotation_y(0.6) * Quat::from_rotation_x(0.3),
                Vec3::ONE,
            ),
            Some(tilted),
        )
        .expect("node");
    for shading in [Shading::Flat, Shading::Clay] {
        let s = settings(200, 150, shading);
        let a = r1.render(&ctx, &scene, &s).expect("first render");
        let b = r1.render(&ctx, &scene, &s).expect("second render");
        let c = r2
            .render(&ctx, &scene, &s)
            .expect("render with a second renderer");
        let bg = scene.background;
        let covered = a
            .pixels()
            .filter(|p| differs_from([p.0[0], p.0[1], p.0[2]], bg, 2))
            .count();
        assert!(covered > 0, "{shading:?}: the scene must draw something");
        assert!(
            a.as_raw() == b.as_raw(),
            "{shading:?}: same renderer, two renders differ"
        );
        assert!(
            a.as_raw() == c.as_raw(),
            "{shading:?}: two renderers differ"
        );
    }
}

// Scope (mesh cache keyed by MeshId): one mesh drawn by two nodes appears at both places.
#[test]
fn shared_mesh_is_drawn_at_every_node() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([0.0, 0.0, 6.0], [0.0, 0.0, 0.0]));
    scene.background = BLACK;
    scene.lights = lights(0.2, Vec3::NEG_Z, 0.8);
    let shared = scene.add_mesh(cube(1.0, GREEN));
    let positions = [Vec3::new(-1.5, 0.0, 0.0), Vec3::new(1.5, 0.0, 0.0)];
    for (i, p) in positions.iter().enumerate() {
        scene
            .add_node(
                format!("n{i}"),
                None,
                Transform::from_translation(*p),
                Some(shared),
            )
            .expect("node");
    }
    let s = settings(320, 240, Shading::Flat);
    let image = r.render(&ctx, &scene, &s).expect("render shared mesh");
    for p in positions {
        let probe = face_probe(&scene.camera, &s, p, 1.0, Vec3::Z, 3.0);
        assert_rgb_near(
            rgb_at(&image, probe),
            [0, 255, 0],
            2,
            &format!("front face of the instance at {p}"),
        );
    }
    // Between the two instances there is only background.
    assert_rgb_near(
        rgb_at(&image, Vec2::new(160.0, 120.0)),
        [0, 0, 0],
        1,
        "gap between instances",
    );
}

// ---------------------------------------------------------------------------------------
// AC7: no back-face culling
// ---------------------------------------------------------------------------------------

// AC7: a single triangle CCW as seen from +Z, viewed from −Z (its back side), is drawn.
#[test]
fn ac7_triangle_seen_from_behind_is_visible() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let tri = [
        Vec3::new(-1.0, -1.0, 0.0),
        Vec3::new(1.0, -1.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    ];
    let mesh = Mesh::new(tri.to_vec(), vec![0, 1, 2], WHITE).expect("triangle mesh");
    assert!(
        mesh.normals()[0].z > 0.99,
        "test setup: front face must point to +Z"
    );
    let mut scene = Scene::new(look_at([0.0, 0.0, -4.0], [0.0, 0.0, 0.0]));
    scene.background = BLACK;
    scene.lights = lights(0.2, Vec3::NEG_Y, 0.8);
    add_mesh_at(&mut scene, "triangle", mesh, Vec3::ZERO);
    for shading in [Shading::Flat, Shading::Clay] {
        let s = settings(160, 120, shading);
        let image = r
            .render(&ctx, &scene, &s)
            .expect("render back-facing triangle");
        let centroid = (tri[0] + tri[1] + tri[2]) / 3.0;
        let probe = project(&scene.camera, centroid, &s);
        let px = rgb_at(&image, probe);
        // Even with ambient only (0.2) the white/clay triangle is far from black.
        assert!(
            differs_from(px, BLACK, 40),
            "{shading:?}: back side of the triangle at {probe} not drawn, got {px:?}"
        );
        assert_rgb_near(rgb_at(&image, Vec2::new(2.0, 2.0)), [0, 0, 0], 1, "corner");
    }
}

// ---------------------------------------------------------------------------------------
// AC8: output size and invalid sizes
// ---------------------------------------------------------------------------------------

// AC8: the output image has exactly the requested (non-square) size.
#[test]
fn ac8_output_size_equals_settings() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([2.5, 2.0, 4.0], [0.0, 0.0, 0.0]));
    add_mesh_at(&mut scene, "cube", cube(1.0, WHITE), Vec3::ZERO);
    for (w, h) in [(321, 123), (64, 200), (1, 1)] {
        let image = r
            .render(&ctx, &scene, &settings(w, h, Shading::Clay))
            .expect("render");
        assert_eq!(image.dimensions(), (w, h), "image size for {w}x{h}");
    }
}

// AC8: a zero width or height returns RenderError::InvalidSize with the requested size.
#[test]
fn ac8_zero_size_is_invalid() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([2.5, 2.0, 4.0], [0.0, 0.0, 0.0]));
    add_mesh_at(&mut scene, "cube", cube(1.0, WHITE), Vec3::ZERO);
    for (w, h) in [(0, 240), (320, 0), (0, 0)] {
        let err = r
            .render(&ctx, &scene, &settings(w, h, Shading::Flat))
            .expect_err("zero size must fail");
        assert!(
            matches!(
                err,
                RenderError::InvalidSize { width_px, height_px, .. }
                    if width_px == w && height_px == h
            ),
            "{w}x{h}: expected InvalidSize, got {err:?}"
        );
    }
}
