//! Golden images of the glTF conformance models (issue #10, AC4).
//!
//! Each test renders one model at 480×320 with the automatic camera and compares it with
//! the owner-approved reference `tests/golden/phase1/<name>.png` (`Tolerance::RENDER`).
//! Before the golden comparison, analytic checks that pass on their own: requested size
//! and a non-background share strictly between 2 % and 90 % (model in frame, not cropped).
//! These tests need a GPU; they run on the development machine (Apple Silicon, Metal).

use vektoris::{RgbaImage, Shading, StillOptions, render_gltf_still};
use vektoris_testkit::{Tolerance, assert_golden, paths::fixture};

const WIDTH_PX: u32 = 480;
const HEIGHT_PX: u32 = 320;

/// Background of a fresh scene (`Scene::new` documents `#9aa4ad`).
const BACKGROUND_RGB: [u8; 3] = [0x9a, 0xa4, 0xad];

/// Renders a conformance fixture at 480×320 with the automatic camera and checks size and
/// coverage analytically.
fn render_checked(rel: &str, shading: Shading) -> RgbaImage {
    let options = StillOptions {
        width_px: WIDTH_PX,
        height_px: HEIGHT_PX,
        shading,
        camera: None,
    };
    let image = render_gltf_still(&fixture(rel), &options)
        .unwrap_or_else(|e| panic!("{rel}: render failed: {e}"));
    assert_eq!(
        image.dimensions(),
        (WIDTH_PX, HEIGHT_PX),
        "{rel}: image size"
    );
    let covered = image
        .pixels()
        .filter(|p| p.0[..3] != BACKGROUND_RGB)
        .count() as f64;
    let share = covered / f64::from(WIDTH_PX * HEIGHT_PX);
    assert!(
        share > 0.02 && share < 0.90,
        "{rel}: non-background share {share:.4} not in (0.02, 0.90)"
    );
    image
}

// AC4: Triangle, flat shading.
#[test]
fn golden_triangle_flat() {
    let image = render_checked("conformance/Triangle/Triangle.gltf", Shading::Flat);
    assert_golden("phase1/triangle_flat", &image, Tolerance::RENDER);
}

// AC4: SimpleMeshes, flat shading.
#[test]
fn golden_simple_meshes_flat() {
    let image = render_checked("conformance/SimpleMeshes/SimpleMeshes.gltf", Shading::Flat);
    assert_golden("phase1/simple_meshes_flat", &image, Tolerance::RENDER);
}

// AC4: BoxVertexColors, flat shading (vertex colours are ignored by the importer).
#[test]
fn golden_box_vertex_colors_flat() {
    let image = render_checked(
        "conformance/BoxVertexColors/BoxVertexColors.glb",
        Shading::Flat,
    );
    assert_golden("phase1/box_vertex_colors_flat", &image, Tolerance::RENDER);
}

// AC4: Box, flat shading.
#[test]
fn golden_box_flat() {
    let image = render_checked("conformance/Box/Box.glb", Shading::Flat);
    assert_golden("phase1/box_flat", &image, Tolerance::RENDER);
}

// AC4: OrientationTest, flat shading.
#[test]
fn golden_orientation_test_flat() {
    let image = render_checked(
        "conformance/OrientationTest/OrientationTest.glb",
        Shading::Flat,
    );
    assert_golden("phase1/orientation_test_flat", &image, Tolerance::RENDER);
}

// AC4: Box, clay shading.
#[test]
fn golden_box_clay() {
    let image = render_checked("conformance/Box/Box.glb", Shading::Clay);
    assert_golden("phase1/box_clay", &image, Tolerance::RENDER);
}
