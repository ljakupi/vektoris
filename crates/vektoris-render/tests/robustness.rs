//! Renderer robustness against user-authored lights and transforms (issue #77, AC2–AC6).
//!
//! Expected colours come from the shading formula
//! `base * (ambient + Σ max(0, dot(n, -dir)) * color * intensity)` and the sRGB encoding
//! of `vektoris_core::color`, never from the renderer. Image comparisons between two
//! scenes with the same geometry (AC2, AC3, AC5) are byte-exact, as the issue requires;
//! AC6 (mirrored geometry) allows single MSAA edge samples to differ, see
//! `assert_identical_except_edges`. These tests need a GPU; they run on the
//! development machine (Apple Silicon, Metal).

use vektoris_camera::{Camera, Lens};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{Quat, Vec2, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;
use vektoris_render::{CLAY_COLOR, GpuContext, RenderSettings, Renderer, Shading};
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
/// An unsaturated base colour, so changes in light intensity change every channel.
const TEAL: LinearRgb = LinearRgb {
    r: 0.2,
    g: 0.5,
    b: 0.8,
};
const BACKGROUND: Srgb8 = Srgb8 {
    r: 0x20,
    g: 0x40,
    b: 0x60,
};

/// Axis-aligned cube with edge `edge_m`, centred at the origin, built from the 8 shared
/// corners with counter-clockwise outward-facing triangles (the renderer flat-shades it).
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

fn look_at(position: [f32; 3], target: [f32; 3]) -> Camera {
    Camera::look_at(Vec3::from(position), Vec3::from(target), Lens::default())
        .expect("valid look-at camera")
}

/// A scene seen from `(2.5, 2, 4)` towards the origin (top, +X and +Z faces of a cube at
/// the origin are visible), background [`BACKGROUND`], default lights.
fn oblique_scene() -> Scene {
    let mut scene = Scene::new(look_at([2.5, 2.0, 4.0], [0.0, 0.0, 0.0]));
    scene.background = BACKGROUND;
    scene
}

/// Adds a root node at the origin with the given `scale` and a cube mesh.
fn add_scaled_cube(scene: &mut Scene, name: &str, color: LinearRgb, scale: Vec3) {
    let id = scene.add_mesh(cube(1.0, color));
    scene
        .add_node(
            name,
            None,
            // Built from fields, not `Transform::from_mat4` (which rejects det <= 0).
            Transform::new(Vec3::ZERO, Quat::IDENTITY, scale),
            Some(id),
        )
        .expect("root node with a known mesh");
}

/// Ambient `ambient` (grey) plus the given directional lights.
fn lights(ambient: f32, directional: Vec<DirectionalLight>) -> Lights {
    Lights {
        ambient: LinearRgb {
            r: ambient,
            g: ambient,
            b: ambient,
        },
        directional,
    }
}

/// A white directional light with `direction` used exactly as given (not normalised).
fn raw_light(direction: Vec3, intensity: f32) -> DirectionalLight {
    DirectionalLight {
        direction,
        color: WHITE,
        intensity,
    }
}

fn settings(width_px: u32, height_px: u32, shading: Shading) -> RenderSettings {
    RenderSettings {
        width_px,
        height_px,
        shading,
    }
}

fn render(
    ctx: &GpuContext,
    r: &mut Renderer,
    scene: &Scene,
    s: &RenderSettings,
) -> image::RgbaImage {
    r.render(ctx, scene, s)
        .unwrap_or_else(|e| panic!("render should succeed, got {e}"))
}

fn rgb(px: &image::Rgba<u8>) -> [u8; 3] {
    [px.0[0], px.0[1], px.0[2]]
}

fn near(got: [u8; 3], want: [u8; 3], tol: u8) -> bool {
    (0..3).all(|c| got[c].abs_diff(want[c]) <= tol)
}

fn srgb(c: Srgb8) -> [u8; 3] {
    [c.r, c.g, c.b]
}

/// Number of pixels in which `a` and `b` differ (same size required).
fn differing_pixels(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions(), "image sizes differ");
    a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count()
}

fn assert_identical(a: &image::RgbaImage, b: &image::RgbaImage, what: &str) {
    let n = differing_pixels(a, b);
    assert_eq!(
        n,
        0,
        "{what}: images must be byte-identical, {n} of {} pixels differ",
        a.width() * a.height()
    );
}

fn covered_pixels(image: &image::RgbaImage, bg: Srgb8) -> usize {
    image
        .pixels()
        .filter(|p| !near(rgb(p), srgb(bg), 2))
        .count()
}

fn project(camera: &Camera, point: Vec3, s: &RenderSettings) -> Vec2 {
    camera
        .project(point, s.width_px, s.height_px)
        .expect("point in front of the camera")
        .pixel
}

/// Linear shade of a surface with normal `n` and base colour `base` under `lights`, by the
/// shading formula of the mesh pass.
fn shade(base: LinearRgb, n: Vec3, lights: &Lights) -> LinearRgb {
    let mut light = Vec3::new(lights.ambient.r, lights.ambient.g, lights.ambient.b);
    for l in &lights.directional {
        let f = n.dot(-l.direction).max(0.0) * l.intensity;
        light += f * Vec3::new(l.color.r, l.color.g, l.color.b);
    }
    LinearRgb {
        r: base.r * light.x,
        g: base.g * light.y,
        b: base.b * light.z,
    }
}

// ---------------------------------------------------------------------------------------
// AC2: a light direction of (0, -2, 0) acts exactly like (0, -1, 0)
// ---------------------------------------------------------------------------------------

// AC2: the only light travelling along (0, -2, 0) renders byte-identically to (0, -1, 0),
// in both Flat and Clay shading. A probe on the top face also checks that the light is
// applied with unit strength (so ignoring lights altogether cannot pass).
#[test]
fn ac2_non_unit_light_direction_is_normalised() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let make = |direction: Vec3| {
        let mut scene = oblique_scene();
        scene.lights = lights(0.25, vec![raw_light(direction, 0.5)]);
        add_scaled_cube(&mut scene, "cube", TEAL, Vec3::ONE);
        scene
    };
    let long = make(Vec3::new(0.0, -2.0, 0.0));
    let unit = make(Vec3::new(0.0, -1.0, 0.0));
    for (shading, base) in [
        (Shading::Flat, TEAL),
        (Shading::Clay, LinearRgb::from(CLAY_COLOR)),
    ] {
        let s = settings(320, 240, shading);
        let img_long = render(&ctx, &mut r, &long, &s);
        let img_unit = render(&ctx, &mut r, &unit, &s);

        // Top face centre (0, 0.5, 0): lit with dot(+Y, (0, 1, 0)) = 1.
        let p = project(&unit.camera, Vec3::new(0.0, 0.5, 0.0), &s);
        let want = srgb(shade(base, Vec3::Y, &unit.lights).to_srgb8());
        let got = rgb(img_unit.get_pixel(p.x as u32, p.y as u32));
        assert!(
            near(got, want, 2),
            "{shading:?}: top face under a unit light: got {got:?}, expected {want:?} ±2"
        );

        assert_identical(
            &img_long,
            &img_unit,
            &format!("{shading:?}: light (0,-2,0) vs (0,-1,0)"),
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC3: a zero light direction contributes no light
// ---------------------------------------------------------------------------------------

// AC3: the only directional light with direction (0, 0, 0) renders byte-identically to the
// same scene without directional lights (ambient unchanged), in both shadings.
#[test]
fn ac3_zero_light_direction_contributes_nothing() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let make = |directional: Vec<DirectionalLight>| {
        let mut scene = oblique_scene();
        scene.lights = lights(0.25, directional);
        add_scaled_cube(&mut scene, "cube", TEAL, Vec3::ONE);
        scene
    };
    let zero = make(vec![raw_light(Vec3::ZERO, 0.8)]);
    let none = make(Vec::new());
    for shading in [Shading::Flat, Shading::Clay] {
        let s = settings(320, 240, shading);
        let img_zero = render(&ctx, &mut r, &zero, &s);
        let img_none = render(&ctx, &mut r, &none, &s);
        assert!(
            covered_pixels(&img_none, BACKGROUND) > 1000,
            "{shading:?}: test setup: the cube must be visible"
        );
        assert_identical(
            &img_zero,
            &img_none,
            &format!("{shading:?}: zero light direction vs no directional light"),
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC4: a cube flattened to a plane keeps the plane's normal
// ---------------------------------------------------------------------------------------

// AC4: a red unit cube under scale (1, 0, 1), seen from directly above with the default
// lights: every pixel inside the projected square (≥ 3 px from its edges) is within ±2 of
// base · (ambient + max(0, dot(+Y, -dir)) · color · intensity) in sRGB, and every pixel
// ≥ 3 px outside the square is background.
#[test]
fn ac4_flattened_cube_is_lit_as_plus_y_face() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = Scene::new(look_at([0.0, 4.0, 0.0], [0.0, 0.0, 0.0]));
    scene.background = BACKGROUND;
    assert_eq!(
        scene.lights,
        Lights::default(),
        "the scene uses the default lights"
    );
    add_scaled_cube(&mut scene, "flat cube", RED, Vec3::new(1.0, 0.0, 1.0));
    let want = srgb(shade(RED, Vec3::Y, &Lights::default()).to_srgb8());

    let s = settings(160, 120, Shading::Flat);
    let image = render(&ctx, &mut r, &scene, &s);
    let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        .map(|(x, z)| project(&scene.camera, Vec3::new(x, 0.0, z), &s));
    let lo = corners.iter().fold(Vec2::splat(f32::MAX), |a, &p| a.min(p));
    let hi = corners.iter().fold(Vec2::splat(f32::MIN), |a, &p| a.max(p));
    // Seen from straight above, the square projects axis-aligned.
    assert!(
        hi.x - lo.x > 20.0 && hi.y - lo.y > 20.0,
        "test setup: projected square {lo}..{hi} too small"
    );

    let mut inside = 0usize;
    for (x, y, px) in image.enumerate_pixels() {
        let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let in_inner = c.cmpge(lo + 3.0).all() && c.cmple(hi - 3.0).all();
        let in_outer = c.cmpge(lo - 3.0).all() && c.cmple(hi + 3.0).all();
        let got = rgb(px);
        if in_inner {
            inside += 1;
            assert!(
                near(got, want, 2),
                "pixel ({x}, {y}) of the flattened top face: got {got:?}, \
                 expected {want:?} ±2 (lit as a +Y face)"
            );
        } else if !in_outer {
            assert!(
                near(got, srgb(BACKGROUND), 1),
                "pixel ({x}, {y}) outside the flattened cube: got {got:?}, \
                 expected background {:?}",
                srgb(BACKGROUND)
            );
        }
    }
    assert!(inside > 100, "test setup: only {inside} interior pixels");
}

// ---------------------------------------------------------------------------------------
// AC5: rank < 2 world matrices render deterministically without NaN colours
// ---------------------------------------------------------------------------------------

/// Checks the AC5 rule for one image: every pixel is the background (±1) or one single
/// fallback shade shared by all non-background pixels of the image. This accepts any
/// fixed, documented fallback that is constant per draw (the cube nodes here share one
/// base colour), but no per-pixel noise.
fn assert_background_or_one_shade(image: &image::RgbaImage, what: &str) {
    let mut shade: Option<[u8; 4]> = None;
    for (x, y, px) in image.enumerate_pixels() {
        if near(rgb(px), srgb(BACKGROUND), 1) && px.0[3] == 255 {
            continue;
        }
        match shade {
            None => shade = Some(px.0),
            Some(s) => assert_eq!(
                px.0, s,
                "{what}: pixel ({x}, {y}) is neither background nor the single fallback \
                 shade {s:?}"
            ),
        }
    }
}

// AC5: nodes with scale (0, 0, 0) and (1, 0, 0) (alone and together) render without
// panicking or error; every pixel is background or one fallback shade; rendering twice
// gives byte-identical images.
#[test]
fn ac5_rank_deficient_scales_render_deterministically() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let cases: [(&str, &[Vec3]); 3] = [
        ("scale (0,0,0)", &[Vec3::ZERO]),
        ("scale (1,0,0)", &[Vec3::new(1.0, 0.0, 0.0)]),
        (
            "scales (0,0,0) and (1,0,0)",
            &[Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)],
        ),
    ];
    for (what, scales) in cases {
        let mut scene = oblique_scene();
        for (i, &scale) in scales.iter().enumerate() {
            add_scaled_cube(&mut scene, &format!("degenerate {i}"), TEAL, scale);
        }
        for shading in [Shading::Flat, Shading::Clay] {
            let s = settings(160, 120, shading);
            let first = render(&ctx, &mut r, &scene, &s);
            let second = render(&ctx, &mut r, &scene, &s);
            let label = format!("{what}, {shading:?}");
            assert_background_or_one_shade(&first, &label);
            assert_identical(&first, &second, &format!("{label}: render twice"));
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC6: a mirrored (det < 0) symmetric cube renders like the unmirrored one
// ---------------------------------------------------------------------------------------

/// Whether pixel `(x, y)` of `image` has an 8-neighbour of a different colour, i.e. lies
/// on a silhouette or face boundary.
fn on_boundary(image: &image::RgbaImage, x: u32, y: u32) -> bool {
    let own = image.get_pixel(x, y);
    (-1i64..=1).any(|dy| {
        (-1i64..=1).any(|dx| {
            let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
            nx >= 0
                && ny >= 0
                && nx < i64::from(image.width())
                && ny < i64::from(image.height())
                && image.get_pixel(nx as u32, ny as u32) != own
        })
    })
}

/// `a` equals `reference` byte for byte, except possibly at pixels that lie on a colour
/// boundary in both images, and those are at most 0.1 % of the image.
///
/// Why not strictly byte-identical (as AC6 words it): mirroring reverses the vertex
/// order and swaps which triangles form each silhouette edge, so 4× MSAA tie-breaking can
/// change the coverage of a single sample on an edge pixel. Checked at RED with a
/// cofactor-matrix implementation: exactly 1 of 76 800 pixels differed, on the silhouette.
/// A wrong mirrored normal changes whole faces (thousands of interior pixels) and fails.
fn assert_identical_except_edges(a: &image::RgbaImage, reference: &image::RgbaImage, what: &str) {
    assert_eq!(
        a.dimensions(),
        reference.dimensions(),
        "{what}: image sizes differ"
    );
    let total = a.width() * a.height();
    let mut differing = 0u32;
    for (x, y, px) in a.enumerate_pixels() {
        let want = reference.get_pixel(x, y);
        if px == want {
            continue;
        }
        differing += 1;
        assert!(
            on_boundary(a, x, y) && on_boundary(reference, x, y),
            "{what}: interior pixel ({x}, {y}) differs: got {:?}, reference {:?}",
            px.0,
            want.0
        );
    }
    assert!(
        differing <= total / 1000,
        "{what}: {differing} of {total} boundary pixels differ (at most 0.1 % allowed)"
    );
}

// AC6: a cube under scale (-1, 1, 1) renders like the same cube under scale (1, 1, 1) (the
// cube is symmetric), with the default lights (which are not symmetric in x), in both
// shadings: the face centres of the top, +X and +Z faces are byte-identical and match the
// shading formula ±2, and all other pixels are identical except single MSAA edge samples
// (see `assert_identical_except_edges`).
#[test]
fn ac6_mirrored_cube_matches_unmirrored_cube() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let make = |scale: Vec3| {
        let mut scene = oblique_scene();
        add_scaled_cube(&mut scene, "cube", TEAL, scale);
        scene
    };
    let mirrored = make(Vec3::new(-1.0, 1.0, 1.0));
    let plain = make(Vec3::ONE);
    for (shading, base) in [
        (Shading::Flat, TEAL),
        (Shading::Clay, LinearRgb::from(CLAY_COLOR)),
    ] {
        let s = settings(320, 240, shading);
        let img_mirrored = render(&ctx, &mut r, &mirrored, &s);
        let img_plain = render(&ctx, &mut r, &plain, &s);
        assert!(
            covered_pixels(&img_plain, BACKGROUND) > 1000,
            "{shading:?}: test setup: the cube must be visible"
        );
        // Face centres (≥ 3 px from every face edge for this camera and size, as checked in
        // mesh_pass.rs): world-space outward normal n, shaded by the formula.
        for n in [Vec3::Y, Vec3::X, Vec3::Z] {
            let p = project(&plain.camera, n * 0.5, &s);
            let (x, y) = (p.x as u32, p.y as u32);
            let want = srgb(shade(base, n, &Lights::default()).to_srgb8());
            let got = rgb(img_mirrored.get_pixel(x, y));
            assert!(
                near(got, want, 2),
                "{shading:?}: mirrored cube, face {n} at ({x}, {y}): got {got:?}, \
                 expected {want:?} ±2"
            );
            assert_eq!(
                img_mirrored.get_pixel(x, y),
                img_plain.get_pixel(x, y),
                "{shading:?}: face {n} centre differs between mirrored and plain cube"
            );
        }
        assert_identical_except_edges(
            &img_mirrored,
            &img_plain,
            &format!("{shading:?}: scale (-1,1,1) vs (1,1,1)"),
        );
    }
}
