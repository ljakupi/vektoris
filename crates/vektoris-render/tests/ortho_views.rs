//! Orthographic plan and elevation renders (issue #32, AC5–AC7). Needs a GPU.
//!
//! Acceptance is analytic: silhouette bounds of non-background pixels and pixel probes,
//! with expected values computed by hand from the framing rules. Reference bounds
//! `[-2, 0, -1]..[2, 1, 1]` at 200×100 px (aspect 2):
//! - plan: 4 m × 2 m visible (`half_height_m = 1`), 50 px per metre; the 1 m box at the
//!   origin (x, z ∈ [-0.5, 0.5]) covers x ∈ [75, 125), y ∈ [25, 75);
//! - elevation: 2 m × 1 m visible (`half_height_m = 0.5`), 100 px per metre; image right
//!   = −Z, so the box covers x ∈ [50, 150) and, spanning y 0..1, y ∈ [0, 100).

use vektoris_camera::{Camera, Lens, OrthoCamera, View};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_core::transform::Transform;
use vektoris_render::{GpuContext, RenderSettings, Renderer, Shading};
use vektoris_scene::{Lights, Primitive, Scene, primitive_mesh};

const W: u32 = 200;
const H: u32 = 100;
const ASPECT: f32 = 2.0;
/// Background `#9aa4ad` (the `Scene::new` default, set explicitly here).
const BACKGROUND: Srgb8 = Srgb8 {
    r: 0x9a,
    g: 0xa4,
    b: 0xad,
};
/// Pure red `#ff0000` in linear RGB.
const RED: LinearRgb = LinearRgb {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};
/// Per-channel tolerance for "this pixel is background".
const BG_TOL: u8 = 2;

fn context() -> GpuContext {
    GpuContext::new().expect("headless GPU context on the development machine")
}

fn renderer(ctx: &GpuContext) -> Renderer {
    Renderer::new(ctx).expect("renderer pipelines")
}

fn settings() -> RenderSettings {
    RenderSettings {
        width_px: W,
        height_px: H,
        shading: Shading::Flat,
    }
}

fn bounds() -> Aabb {
    Aabb {
        min: Vec3::new(-2.0, 0.0, -1.0),
        max: Vec3::new(2.0, 1.0, 1.0),
    }
}

/// A `1 × 1 × 1` red box (ground point at the origin, so y ∈ [0, 1]) lit by white
/// ambient 1.0 only, so every face is exactly `#ff0000`. The scene camera sits at
/// `(0, 0.5, 10)` looking away from the box (+Z): a render that used it would show only
/// background.
fn red_box_scene() -> Scene {
    let camera = Camera::look_at(
        Vec3::new(0.0, 0.5, 10.0),
        Vec3::new(0.0, 0.5, 20.0),
        Lens::default(),
    )
    .expect("valid scene camera");
    let mut scene = Scene::new(camera);
    scene.background = BACKGROUND;
    scene.lights = Lights {
        ambient: LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
        directional: Vec::new(),
    };
    let mesh = primitive_mesh(Primitive::Box, Vec3::ONE, RED).expect("unit box mesh");
    let id = scene.add_mesh(mesh);
    scene
        .add_node("box", None, Transform::IDENTITY, Some(id))
        .expect("root node with a known mesh");
    scene
}

fn rgb(image: &image::RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn is_background(px: [u8; 3]) -> bool {
    px[0].abs_diff(BACKGROUND.r) <= BG_TOL
        && px[1].abs_diff(BACKGROUND.g) <= BG_TOL
        && px[2].abs_diff(BACKGROUND.b) <= BG_TOL
}

fn assert_red_dominant(image: &image::RgbaImage, x: u32, y: u32) {
    let px = rgb(image, x, y);
    assert!(
        px[0] >= 200 && px[1] <= 40 && px[2] <= 40,
        "pixel ({x}, {y}) should be red-dominant, got {px:?}"
    );
}

fn assert_background(image: &image::RgbaImage, x: u32, y: u32) {
    let px = rgb(image, x, y);
    assert!(
        is_background(px),
        "pixel ({x}, {y}) should be background {BACKGROUND:?} ±{BG_TOL}, got {px:?}"
    );
}

/// Half-open pixel bounds `[x0, x1) × [y0, y1)` of all non-background pixels.
fn silhouette(image: &image::RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut out: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in image.enumerate_pixels() {
        if is_background([p.0[0], p.0[1], p.0[2]]) {
            continue;
        }
        out = Some(match out {
            None => (x, y, x + 1, y + 1),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
        });
    }
    out
}

fn assert_silhouette(image: &image::RgbaImage, want: (u32, u32, u32, u32), what: &str) {
    assert_eq!(image.dimensions(), (W, H), "{what}: image size");
    let got = silhouette(image).unwrap_or_else(|| panic!("{what}: image is all background"));
    let names = ["x0", "y0", "x1", "y1"];
    let got_a = [got.0, got.1, got.2, got.3];
    let want_a = [want.0, want.1, want.2, want.3];
    for i in 0..4 {
        assert!(
            got_a[i].abs_diff(want_a[i]) <= 1,
            "{what}: silhouette {} = {} but expected {} ±1 px (got [{}, {}) × [{}, {}))",
            names[i],
            got_a[i],
            want_a[i],
            got.0,
            got.2,
            got.1,
            got.3
        );
    }
}

// AC5: plan render of the red box covers x ∈ [75, 125), y ∈ [25, 75) ±1 px; (100, 50) is
// red, (60, 50) is background.
#[test]
fn plan_render_silhouette_and_probes() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let scene = red_box_scene();
    let view = View::Orthographic(OrthoCamera::plan(&bounds(), ASPECT, 1.0).expect("plan"));
    let image = r
        .render_view(&ctx, &scene, &view, &settings())
        .expect("plan render");
    assert_silhouette(&image, (75, 25, 125, 75), "plan");
    assert_red_dominant(&image, 100, 50);
    assert_background(&image, 60, 50);
    // Just inside each silhouette edge (2 px in) is red, just outside (2 px out) is not.
    assert_red_dominant(&image, 77, 50);
    assert_red_dominant(&image, 122, 50);
    assert_red_dominant(&image, 100, 27);
    assert_red_dominant(&image, 100, 72);
    assert_background(&image, 72, 50);
    assert_background(&image, 127, 50);
    assert_background(&image, 100, 22);
    assert_background(&image, 100, 77);
}

// AC6: elevation render of the red box covers x ∈ [50, 150) and the full height
// y ∈ [0, 100), ±1 px.
#[test]
fn elevation_render_silhouette_and_probes() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let scene = red_box_scene();
    let view =
        View::Orthographic(OrthoCamera::elevation(&bounds(), ASPECT, 1.0).expect("elevation"));
    let image = r
        .render_view(&ctx, &scene, &view, &settings())
        .expect("elevation render");
    assert_silhouette(&image, (50, 0, 150, 100), "elevation");
    assert_red_dominant(&image, 100, 50);
    assert_red_dominant(&image, 52, 50);
    assert_red_dominant(&image, 147, 50);
    assert_red_dominant(&image, 100, 1);
    assert_red_dominant(&image, 100, 98);
    assert_background(&image, 47, 50);
    assert_background(&image, 152, 50);
    assert_background(&image, 20, 50);
}

// AC7: render(scene) and render_view(scene, Perspective(scene.camera)) are bit-identical.
#[test]
fn render_equals_render_view_with_scene_camera() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let mut scene = red_box_scene();
    scene.lights = Lights::default();
    scene.camera = Camera::look_at(
        Vec3::new(2.5, 2.0, 4.0),
        Vec3::new(0.0, 0.5, 0.0),
        Lens::default(),
    )
    .expect("valid camera");
    let s = RenderSettings {
        width_px: 160,
        height_px: 120,
        shading: Shading::Flat,
    };
    let via_render = r.render(&ctx, &scene, &s).expect("render");
    // Guard against a vacuous comparison: the box is visible.
    assert!(
        silhouette(&via_render).is_some(),
        "test setup: the perspective render should show the box"
    );
    let via_view = r
        .render_view(&ctx, &scene, &View::Perspective(scene.camera), &s)
        .expect("render_view");
    assert_eq!(via_view.dimensions(), via_render.dimensions(), "image size");
    assert!(
        via_view.as_raw() == via_render.as_raw(),
        "render and render_view(Perspective(scene.camera)) differ"
    );
}
