//! `render_gltf_still`: size, framing, explicit camera and errors (issue #10, AC1–AC3).
//!
//! Acceptance is analytic: coverage counts of non-background pixels, an all-background
//! image for a camera looking away, a silhouette bounding box compared with
//! `Camera::project` of the model's bounding-box corners, and the automatic camera
//! compared with the camera the issue specifies (`Camera::fit_to_bounds` along
//! `(1.0, 0.6, 1.4)`, margin 1.15, default lens, aspect `w / h`).
//! These tests need a GPU; they run on the development machine (Apple Silicon, Metal).

use std::path::PathBuf;

use vektoris::{Error, RgbaImage, Shading, StillOptions, render_gltf_still};
use vektoris_assets::gltf_import::import_gltf;
use vektoris_camera::{Camera, Lens};
use vektoris_core::glam::Vec3;
use vektoris_scene::Scene;
use vektoris_testkit::{Tolerance, compare, paths::fixture};

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// The five conformance models: (label, fixture path below `tests/`).
const MODELS: [(&str, &str); 5] = [
    ("Triangle", "conformance/Triangle/Triangle.gltf"),
    ("SimpleMeshes", "conformance/SimpleMeshes/SimpleMeshes.gltf"),
    (
        "BoxVertexColors",
        "conformance/BoxVertexColors/BoxVertexColors.glb",
    ),
    ("Box", "conformance/Box/Box.glb"),
    (
        "OrientationTest",
        "conformance/OrientationTest/OrientationTest.glb",
    ),
];

fn box_path() -> PathBuf {
    fixture("conformance/Box/Box.glb")
}

/// The background colour of a fresh scene (`Scene::new` documents `#9aa4ad`), as RGB.
fn background_rgb() -> [u8; 3] {
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Lens::default())
        .expect("valid look-at");
    let bg = Scene::new(camera).background;
    assert_eq!(
        [bg.r, bg.g, bg.b],
        [0x9a, 0xa4, 0xad],
        "Scene::new background as documented"
    );
    [bg.r, bg.g, bg.b]
}

fn is_background(pixel: &image::Rgba<u8>, bg: [u8; 3]) -> bool {
    pixel.0[..3] == bg
}

/// Number of pixels whose RGB differs from the background.
fn non_background_count(image: &RgbaImage) -> u64 {
    let bg = background_rgb();
    image.pixels().filter(|p| !is_background(p, bg)).count() as u64
}

/// Inclusive pixel bounding box `(min_x, min_y, max_x, max_y)` of non-background pixels.
fn silhouette_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let bg = background_rgb();
    let mut result: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in image.enumerate_pixels() {
        if is_background(p, bg) {
            continue;
        }
        result = Some(match result {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    result
}

fn options(
    width_px: u32,
    height_px: u32,
    shading: Shading,
    camera: Option<Camera>,
) -> StillOptions {
    StillOptions {
        width_px,
        height_px,
        shading,
        camera,
    }
}

// ---------------------------------------------------------------------------------------
// Interface sketch: defaults
// ---------------------------------------------------------------------------------------

// Interface sketch: `StillOptions::default()` is 640×360, flat shading, automatic camera.
#[test]
fn still_options_default_is_640x360_flat_auto_camera() {
    let d = StillOptions::default();
    assert_eq!(d.width_px, 640);
    assert_eq!(d.height_px, 360);
    assert_eq!(d.shading, Shading::Flat);
    assert_eq!(d.camera, None);
}

// ---------------------------------------------------------------------------------------
// AC1: requested size, model in frame and not cropped away
// ---------------------------------------------------------------------------------------

// AC1: every conformance model renders at the requested size (480×320, flat, auto camera)
// with a non-background share strictly between 2 % and 90 %.
#[test]
fn conformance_models_fill_between_2_and_90_percent_flat() {
    let (w, h) = (480, 320);
    for (label, rel) in MODELS {
        let image = render_gltf_still(&fixture(rel), &options(w, h, Shading::Flat, None))
            .unwrap_or_else(|e| panic!("{label}: render failed: {e}"));
        assert_eq!(image.dimensions(), (w, h), "{label}: image size");
        let share = non_background_count(&image) as f64 / f64::from(w * h);
        assert!(
            share > 0.02 && share < 0.90,
            "{label}: non-background share {share:.4} not in (0.02, 0.90)"
        );
    }
}

// AC1: the requested size is honoured for a non-default, non-square, odd size and for
// clay shading (width and height not swapped, no default size used).
#[test]
fn box_clay_has_requested_odd_size_and_is_in_frame() {
    let (w, h) = (257, 131);
    let image = render_gltf_still(&box_path(), &options(w, h, Shading::Clay, None))
        .expect("render Box in clay");
    assert_eq!(image.dimensions(), (w, h));
    let share = non_background_count(&image) as f64 / f64::from(w * h);
    assert!(
        share > 0.02 && share < 0.90,
        "non-background share {share:.4} not in (0.02, 0.90)"
    );
}

// AC1 (automatic camera, from the issue's scope): with `camera: None` the image equals the
// render from `Camera::fit_to_bounds(model bounds, (1.0, 0.6, 1.4), Lens::default(),
// w / h, 1.15)` given explicitly.
#[test]
fn auto_camera_matches_fit_to_bounds_front_right_above() {
    let (w, h) = (480, 320);
    for (label, rel) in [MODELS[1], MODELS[3], MODELS[4]] {
        let path = fixture(rel);
        let bounds = import_gltf(&path)
            .expect("conformance model imports")
            .bounds()
            .expect("model has meshes");
        let expected_camera = Camera::fit_to_bounds(
            &bounds,
            Vec3::new(1.0, 0.6, 1.4),
            Lens::default(),
            w as f32 / h as f32,
            1.15,
        )
        .expect("valid fit");
        let auto = render_gltf_still(&path, &options(w, h, Shading::Flat, None))
            .unwrap_or_else(|e| panic!("{label}: auto render failed: {e}"));
        let explicit =
            render_gltf_still(&path, &options(w, h, Shading::Flat, Some(expected_camera)))
                .unwrap_or_else(|e| panic!("{label}: explicit render failed: {e}"));
        assert!(
            non_background_count(&explicit) > u64::from(w * h) / 50,
            "{label}: the reference view must show the model"
        );
        let cmp = compare(&explicit, &auto, Tolerance::RENDER).expect("same size");
        assert!(
            cmp.passes(Tolerance::RENDER),
            "{label}: auto camera differs from fit_to_bounds((1, 0.6, 1.4), margin 1.15): \
             {} of {} pixels differ (max delta {})",
            cmp.differing_pixels,
            cmp.total_pixels,
            cmp.max_channel_delta
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC2: an explicit camera is used
// ---------------------------------------------------------------------------------------

// AC2: a camera far in front of every model, looking further away along +Z, sees nothing:
// every pixel is background (all conformance models lie within |z| < 50 m).
#[test]
fn camera_looking_away_gives_all_background() {
    let (w, h) = (160, 120);
    let away = Camera::look_at(
        Vec3::new(0.0, 0.0, 100.0),
        Vec3::new(0.0, 0.0, 200.0),
        Lens::default(),
    )
    .expect("valid look-at");
    for (label, rel) in MODELS {
        let image = render_gltf_still(&fixture(rel), &options(w, h, Shading::Flat, Some(away)))
            .unwrap_or_else(|e| panic!("{label}: render failed: {e}"));
        assert_eq!(image.dimensions(), (w, h), "{label}: image size");
        assert_eq!(
            non_background_count(&image),
            0,
            "{label}: camera looking away must give an all-background image"
        );
    }
}

// AC2: with an explicit oblique camera, the Box silhouette matches the projection of its
// bounding-box corners (the box is convex, so its silhouette's bounding box is the
// bounding box of its projected corners), within 1 px.
#[test]
fn explicit_camera_silhouette_matches_projected_box_corners() {
    let (w, h) = (320, 240);
    let camera = Camera::look_at(Vec3::new(1.5, 1.0, 3.5), Vec3::ZERO, Lens::default())
        .expect("valid look-at");
    let bounds = import_gltf(&box_path())
        .expect("Box imports")
        .bounds()
        .expect("Box has meshes");
    let (mut ex0, mut ey0, mut ex1, mut ey1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for i in 0..8u32 {
        let corner = Vec3::new(
            if i & 4 != 0 {
                bounds.max.x
            } else {
                bounds.min.x
            },
            if i & 2 != 0 {
                bounds.max.y
            } else {
                bounds.min.y
            },
            if i & 1 != 0 {
                bounds.max.z
            } else {
                bounds.min.z
            },
        );
        let p = camera
            .project(corner, w, h)
            .expect("corner in front of the camera")
            .pixel;
        ex0 = ex0.min(p.x);
        ey0 = ey0.min(p.y);
        ex1 = ex1.max(p.x);
        ey1 = ey1.max(p.y);
    }
    let image = render_gltf_still(&box_path(), &options(w, h, Shading::Flat, Some(camera)))
        .expect("render Box");
    let (x0, y0, x1, y1) = silhouette_bounds(&image).expect("Box is visible");
    let near = |observed: u32, expected: f32| (observed as f32 - expected.floor()).abs() <= 1.0;
    assert!(
        near(x0, ex0) && near(y0, ey0) && near(x1, ex1) && near(y1, ey1),
        "silhouette ({x0}, {y0})–({x1}, {y1}) vs projected corners \
         ({ex0:.1}, {ey0:.1})–({ex1:.1}, {ey1:.1})"
    );
}

// ---------------------------------------------------------------------------------------
// AC3: missing file
// ---------------------------------------------------------------------------------------

// AC3: a path that does not exist returns `Error::Import`.
#[test]
fn missing_file_returns_import_error() {
    let path = fixture("conformance/DoesNotExist/missing.glb");
    assert!(!path.exists(), "fixture path must not exist");
    let result = render_gltf_still(&path, &options(160, 120, Shading::Flat, None));
    assert!(
        matches!(result, Err(Error::Import(_))),
        "expected Err(Error::Import(_)), got {result:?}"
    );
}
