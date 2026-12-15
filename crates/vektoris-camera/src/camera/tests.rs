//! Tests for `Camera` (issue #4, criteria 3 to 8).
//!
//! Most tests use an 18 mm lens on a 36 mm sensor (horizontal FOV exactly 90°, so
//! tan(hfov/2) = 1) and a 1600×900 image (aspect 16/9, tan(vfov/2) = 9/16 = 0.5625).
//! A point at view depth d and view offset (x, y) therefore lands at
//! pixel x = (1 + x/d) / 2 · 1600 and pixel y = (1 − y/(0.5625·d)) / 2 · 900.

use super::{Camera, CameraError};
use crate::lens::Lens;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Vec2, Vec3, Vec4};

const W: u32 = 1600;
const H: u32 = 900;

fn lens(focal_length_mm: f32) -> Lens {
    Lens {
        focal_length_mm,
        sensor_mm: [36.0, 24.0],
        near_m: 0.05,
        far_m: 500.0,
    }
}

/// The camera of criterion 3: at z = 5 looking at the origin, 90° horizontal FOV.
fn front_camera() -> Camera {
    Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, lens(18.0)).expect("valid look-at")
}

fn assert_near(actual: f32, expected: f32, eps: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= eps,
        "{what}: expected {expected}, got {actual} (eps {eps})"
    );
}

fn assert_vec3_near(actual: Vec3, expected: Vec3, eps: f32, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "{what}: expected {expected:?}, got {actual:?} (eps {eps})"
    );
}

fn assert_pixel(cam: &Camera, point: Vec3, expected: Vec2, eps: f32) {
    let p = cam
        .project(point, W, H)
        .unwrap_or_else(|| panic!("{point:?} should be in front of the camera"));
    assert!(
        (p.pixel - expected).abs().max_element() <= eps,
        "{point:?}: expected pixel {expected:?}, got {:?} (eps {eps})",
        p.pixel
    );
}

fn pixel(cam: &Camera, point: Vec3) -> Vec2 {
    cam.project(point, W, H)
        .unwrap_or_else(|| panic!("{point:?} should be in front of the camera"))
        .pixel
}

// ---------------------------------------------------------------------------------------
// AC3
// ---------------------------------------------------------------------------------------

// AC3: look_at([0,0,5], [0,0,0]) looks down −Z.
#[test]
fn look_at_from_plus_z_has_forward_minus_z() {
    assert_vec3_near(front_camera().forward(), Vec3::NEG_Z, 1e-6, "forward");
}

// AC3: the view matrix maps the camera position to the origin and the target to
// (0, 0, −5) (camera looks down local −Z).
#[test]
fn view_matrix_maps_target_onto_negative_view_z() {
    let view = front_camera().view_matrix();
    assert_vec3_near(
        view.transform_point3(Vec3::new(0.0, 0.0, 5.0)),
        Vec3::ZERO,
        1e-6,
        "camera position in view space",
    );
    assert_vec3_near(
        view.transform_point3(Vec3::ZERO),
        Vec3::new(0.0, 0.0, -5.0),
        1e-6,
        "target in view space",
    );
}

// AC3: points on the optical axis project to the exact image centre with depth = distance.
#[test]
fn optical_axis_projects_to_image_centre_with_distance_as_depth() {
    let cam = front_camera();
    let p = cam.project(Vec3::ZERO, W, H).expect("in front");
    assert_near(p.pixel.x, 800.0, 1e-4, "centre x");
    assert_near(p.pixel.y, 450.0, 1e-4, "centre y");
    assert_near(p.depth_m, 5.0, 1e-5, "depth of origin");

    let q = cam
        .project(Vec3::new(0.0, 0.0, -3.0), W, H)
        .expect("in front");
    assert_near(q.pixel.x, 800.0, 1e-4, "centre x");
    assert_near(q.pixel.y, 450.0, 1e-4, "centre y");
    assert_near(q.depth_m, 8.0, 1e-5, "depth of (0,0,-3)");

    // Odd image size: centre is (width/2, height/2), not a pixel index.
    let r = cam.project(Vec3::ZERO, 641, 481).expect("in front");
    assert_near(r.pixel.x, 320.5, 1e-4, "odd-size centre x");
    assert_near(r.pixel.y, 240.5, 1e-4, "odd-size centre y");
}

// ---------------------------------------------------------------------------------------
// AC4
// ---------------------------------------------------------------------------------------

// AC4: with hfov = 90°, the point (d, 0, 5 − d) sits on the right edge of the frustum
// (view x = depth) and must project to x = width; the mirrored point to x = 0.
#[test]
fn horizontal_fov_edges_project_to_left_and_right_image_borders() {
    let cam = front_camera();
    assert_pixel(
        &cam,
        Vec3::new(5.0, 0.0, 0.0),
        Vec2::new(1600.0, 450.0),
        1e-3,
    );
    assert_pixel(&cam, Vec3::new(-5.0, 0.0, 0.0), Vec2::new(0.0, 450.0), 1e-3);
    // Depth 2: view x = 2 is the edge as well.
    assert_pixel(
        &cam,
        Vec3::new(2.0, 0.0, 3.0),
        Vec2::new(1600.0, 450.0),
        1e-3,
    );
}

// AC4: tan(vfov/2) = 9/16, so at depth 5 the top edge is at view y = 2.8125 → y = 0,
// and the bottom edge at view y = −2.8125 → y = height.
#[test]
fn vertical_fov_edges_project_to_top_and_bottom_image_borders() {
    let cam = front_camera();
    assert_pixel(
        &cam,
        Vec3::new(0.0, 2.8125, 0.0),
        Vec2::new(800.0, 0.0),
        1e-3,
    );
    assert_pixel(
        &cam,
        Vec3::new(0.0, -2.8125, 0.0),
        Vec2::new(800.0, 900.0),
        1e-3,
    );
}

// AC4: a general point. (1, 0.5, 0) at depth 5:
// x = (1 + 0.2) / 2 · 1600 = 960; y = (1 − 0.1/0.5625) / 2 · 900 = 370.
#[test]
fn general_point_projects_to_hand_computed_pixel() {
    assert_pixel(
        &front_camera(),
        Vec3::new(1.0, 0.5, 0.0),
        Vec2::new(960.0, 370.0),
        1e-3,
    );
}

// AC4: +X world appears to the right and +Y world up (smaller y) for the camera of AC3.
#[test]
fn plus_x_is_right_and_plus_y_is_up_in_the_image() {
    let cam = front_camera();
    let right = pixel(&cam, Vec3::X);
    assert!(
        right.x > 800.0 + 100.0,
        "+X should be right of centre: {right:?}"
    );
    assert_near(
        right.y,
        450.0,
        1e-3,
        "+X stays on the horizontal centre line",
    );
    let up = pixel(&cam, Vec3::Y);
    assert!(up.y < 450.0 - 50.0, "+Y should be above centre: {up:?}");
    assert_near(up.x, 800.0, 1e-3, "+Y stays on the vertical centre line");
}

// AC4: orientation for a camera that is not on the Z axis. At (5, 0, 0) looking at the
// origin: forward = −X, right = forward × up = (−X) × Y = −Z, so (0, 0, −5) is the
// right edge; +Y is still up.
#[test]
fn side_camera_has_minus_z_on_the_right_and_plus_y_up() {
    let cam = Camera::look_at(Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO, lens(18.0)).expect("valid");
    assert_vec3_near(cam.forward(), Vec3::NEG_X, 1e-6, "forward");
    assert_pixel(
        &cam,
        Vec3::new(0.0, 0.0, -5.0),
        Vec2::new(1600.0, 450.0),
        1e-3,
    );
    assert_pixel(
        &cam,
        Vec3::new(0.0, 2.8125, 0.0),
        Vec2::new(800.0, 0.0),
        1e-3,
    );
}

// ---------------------------------------------------------------------------------------
// AC5
// ---------------------------------------------------------------------------------------

// AC5: points behind the camera (or exactly in its plane, depth 0) give None.
#[test]
fn points_behind_the_camera_are_not_projected() {
    let cam = front_camera();
    assert_eq!(cam.project(Vec3::new(0.0, 0.0, 6.0), W, H), None);
    assert_eq!(cam.project(Vec3::new(3.0, -1.0, 100.0), W, H), None);
    assert_eq!(cam.project(Vec3::new(1.0, 0.0, 5.0), W, H), None, "depth 0");
    // Just in front still projects.
    let p = cam
        .project(Vec3::new(0.0, 0.0, 4.9), W, H)
        .expect("in front");
    assert_near(p.depth_m, 0.1, 1e-5, "depth just in front");
}

// AC5: look_at with target == position is degenerate.
#[test]
fn look_at_target_equal_to_position_is_degenerate() {
    let p = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(
        Camera::look_at(p, p, lens(35.0)),
        Err(CameraError::DegenerateLookAt)
    );
}

// ---------------------------------------------------------------------------------------
// AC6
// ---------------------------------------------------------------------------------------

// AC6: straight down. Up hint −Z: right = (−Y) × (−Z) = +X, image up = −Z.
// (0, 0, −1) at depth 10: y = (1 − 0.1/0.5625) / 2 · 900 = 370; (1, 0, 0): x = 1.1/2 · 1600 = 880.
#[test]
fn looking_straight_down_has_minus_z_at_the_top() {
    let cam = Camera::look_at(Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO, lens(18.0))
        .expect("top-down look-at must succeed");
    assert_vec3_near(cam.forward(), Vec3::NEG_Y, 1e-6, "forward");
    let centre = pixel(&cam, Vec3::ZERO);
    let minus_z = pixel(&cam, Vec3::NEG_Z);
    assert!(
        minus_z.y < centre.y,
        "-Z must be above the image centre: {minus_z:?} vs {centre:?}"
    );
    assert_pixel(&cam, Vec3::NEG_Z, Vec2::new(800.0, 370.0), 1e-3);
    assert_pixel(&cam, Vec3::X, Vec2::new(880.0, 450.0), 1e-3);
    assert_near(
        cam.project(Vec3::ZERO, W, H).expect("in front").depth_m,
        10.0,
        1e-5,
        "depth",
    );
}

// AC6 (up-vector rule from the interface sketch): straight up also uses the −Z hint.
// forward = +Y, right = Y × (−Z) = −X, image up = (−X) × Y = −Z.
#[test]
fn looking_straight_up_has_minus_z_at_the_top_and_plus_x_left() {
    let cam = Camera::look_at(Vec3::new(0.0, -10.0, 0.0), Vec3::ZERO, lens(18.0))
        .expect("bottom-up look-at must succeed");
    assert_vec3_near(cam.forward(), Vec3::Y, 1e-6, "forward");
    assert_pixel(&cam, Vec3::NEG_Z, Vec2::new(800.0, 370.0), 1e-3);
    assert_pixel(&cam, Vec3::X, Vec2::new(720.0, 450.0), 1e-3);
}

// AC6 (up-vector rule): a view direction 0.0057° off −Y (within 0.1°) still uses the −Z
// hint, so −Z is at the top. With a +Y hint the image would instead have ±Z on the sides.
#[test]
fn nearly_vertical_view_within_tenth_degree_uses_minus_z_up_hint() {
    let target = Vec3::new(0.001, 0.0, 0.0);
    let cam = Camera::look_at(Vec3::new(0.0, 10.0, 0.0), target, lens(18.0)).expect("valid");
    let centre = pixel(&cam, target);
    let minus_z = pixel(&cam, target + Vec3::NEG_Z);
    assert!(
        centre.y - minus_z.y > 70.0,
        "-Z must be clearly above centre: {minus_z:?} vs {centre:?}"
    );
    assert!(
        (minus_z.x - centre.x).abs() < 1.0,
        "-Z must be straight above centre: {minus_z:?} vs {centre:?}"
    );
}

// AC6 (up-vector rule): 1.15° off vertical (outside 0.1°) uses the +Y hint:
// forward ≈ (0.02, −1, 0)/|·|, right = forward × Y ∝ +Z, so +Z appears to the right
// (≈ 0.1 · 800 = 80 px) and stays on the horizontal centre line.
#[test]
fn view_more_than_tenth_degree_off_vertical_uses_plus_y_up_hint() {
    let target = Vec3::new(0.2, 0.0, 0.0);
    let cam = Camera::look_at(Vec3::new(0.0, 10.0, 0.0), target, lens(18.0)).expect("valid");
    let centre = pixel(&cam, target);
    let plus_z = pixel(&cam, target + Vec3::Z);
    assert!(
        plus_z.x - centre.x > 70.0,
        "+Z must be right of centre: {plus_z:?} vs {centre:?}"
    );
    assert!(
        (plus_z.y - centre.y).abs() < 1.0,
        "+Z must be level with the centre: {plus_z:?} vs {centre:?}"
    );
}

// ---------------------------------------------------------------------------------------
// AC7
// ---------------------------------------------------------------------------------------

fn unit_cube() -> Aabb {
    Aabb {
        min: Vec3::ZERO,
        max: Vec3::ONE,
    }
}

fn corners(b: &Aabb) -> [Vec3; 8] {
    let (lo, hi) = (b.min, b.max);
    [
        Vec3::new(lo.x, lo.y, lo.z),
        Vec3::new(hi.x, lo.y, lo.z),
        Vec3::new(lo.x, hi.y, lo.z),
        Vec3::new(hi.x, hi.y, lo.z),
        Vec3::new(lo.x, lo.y, hi.z),
        Vec3::new(hi.x, lo.y, hi.z),
        Vec3::new(lo.x, hi.y, hi.z),
        Vec3::new(hi.x, hi.y, hi.z),
    ]
}

/// Image sizes covering landscape, square, portrait and wide aspects.
const SIZES: [(u32, u32); 4] = [(1600, 900), (900, 900), (900, 1600), (2350, 1000)];

/// Fits the unit cube and returns, per corner, its pixel position (all must be in frame);
/// also checks that the camera sits on the given ray and looks at the box centre.
/// Returns the smallest distance of any corner to an image edge as a fraction of that
/// image dimension.
fn fit_and_check(direction: Vec3, (w, h): (u32, u32)) -> f32 {
    let cube = unit_cube();
    let aspect = w as f32 / h as f32;
    let what = format!("direction {direction:?}, {w}x{h}");
    let cam = Camera::fit_to_bounds(&cube, direction, lens(35.0), aspect, 1.1)
        .unwrap_or_else(|e| panic!("{what}: fit_to_bounds failed: {e}"));

    let centre = Vec3::splat(0.5);
    let offset = cam.position - centre;
    assert!(
        offset.length() > 0.866,
        "{what}: camera must be outside the bounding sphere"
    );
    assert_vec3_near(
        offset.normalize(),
        direction.normalize(),
        1e-5,
        &format!("{what}: camera on the ray"),
    );
    assert_vec3_near(
        cam.forward(),
        -direction.normalize(),
        1e-5,
        &format!("{what}: looks at the centre"),
    );
    let c = cam.project(centre, w, h).expect("centre in front");
    assert_near(
        c.pixel.x,
        w as f32 / 2.0,
        1e-2,
        &format!("{what}: centre x"),
    );
    assert_near(
        c.pixel.y,
        h as f32 / 2.0,
        1e-2,
        &format!("{what}: centre y"),
    );

    let mut closest = f32::INFINITY;
    for corner in corners(&cube) {
        let p = cam
            .project(corner, w, h)
            .unwrap_or_else(|| panic!("{what}: corner {corner:?} behind the camera"));
        let (x, y) = (p.pixel.x, p.pixel.y);
        assert!(
            (0.0..=w as f32).contains(&x) && (0.0..=h as f32).contains(&y),
            "{what}: corner {corner:?} outside the image at {:?}",
            p.pixel
        );
        let fx = x / w as f32;
        let fy = y / h as f32;
        closest = closest.min(fx).min(1.0 - fx).min(fy).min(1.0 - fy);
    }
    closest
}

// AC7: all 8 corners are inside the image for axis-aligned and oblique directions
// (including straight down and straight up) and every aspect.
#[test]
fn fit_to_bounds_keeps_all_corners_in_frame() {
    let directions = [
        Vec3::Z,
        Vec3::X,
        Vec3::NEG_Z,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(-2.0, 1.0, 1.0),
        Vec3::new(1.0, -1.0, 0.5),
        Vec3::new(0.3, 1.0, 0.2),
        Vec3::new(1.0, 0.5, -2.0),
    ];
    for direction in directions {
        for size in SIZES {
            fit_and_check(direction, size);
        }
    }
}

// AC7: for oblique directions with margin 1.1, the framing is tight: some corner lies
// within 15 % of an image edge. (Hand computation with the bounding-sphere rule
// d = 1.1·r / sin(min(hfov, vfov)/2), r = √3/2, gives 3–12 % for these directions. For
// axis-aligned views the cube's silhouette is only 0.5/0.866 of the sphere, which leaves
// ≈ 19–21 % even with an exact sphere fit, so they are checked for containment only.)
#[test]
fn fit_to_bounds_frames_tightly_for_oblique_directions() {
    let directions = [
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(-2.0, 1.0, 1.0),
        Vec3::new(1.0, -1.0, 0.5),
        Vec3::new(0.3, 1.0, 0.2),
    ];
    for direction in directions {
        for size in SIZES {
            let closest = fit_and_check(direction, size);
            assert!(
                closest <= 0.15,
                "direction {direction:?}, size {size:?}: closest corner is {:.1} % from an edge",
                closest * 100.0
            );
        }
    }
}

// Interface sketch: a non-positive or non-finite aspect is rejected with InvalidAspect.
#[test]
fn fit_to_bounds_rejects_invalid_aspect() {
    let cube = unit_cube();
    assert_eq!(
        Camera::fit_to_bounds(&cube, Vec3::Z, lens(35.0), 0.0, 1.1),
        Err(CameraError::InvalidAspect { aspect: 0.0 })
    );
    assert_eq!(
        Camera::fit_to_bounds(&cube, Vec3::Z, lens(35.0), -1.5, 1.1),
        Err(CameraError::InvalidAspect { aspect: -1.5 })
    );
}

// ---------------------------------------------------------------------------------------
// AC8
// ---------------------------------------------------------------------------------------

fn ndc(cam: &Camera, aspect: f32, view_point: Vec3) -> Vec3 {
    let clip =
        cam.projection_matrix(aspect) * Vec4::new(view_point.x, view_point.y, view_point.z, 1.0);
    clip.truncate() / clip.w
}

// AC8: view depth near_m → NDC z = 0, far_m → NDC z = 1 (wgpu depth range 0..1).
#[test]
fn projection_maps_near_to_zero_and_far_to_one() {
    for (near_m, far_m) in [(0.05, 500.0), (0.5, 20.0)] {
        let cam = Camera::look_at(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            Lens {
                near_m,
                far_m,
                ..lens(18.0)
            },
        )
        .expect("valid");
        let aspect = 16.0 / 9.0;
        let z_near = ndc(&cam, aspect, Vec3::new(0.0, 0.0, -near_m)).z;
        let z_far = ndc(&cam, aspect, Vec3::new(0.0, 0.0, -far_m)).z;
        assert_near(z_near, 0.0, 1e-6, &format!("near {near_m}: NDC z"));
        assert_near(z_far, 1.0, 1e-5, &format!("far {far_m}: NDC z"));
        let z_mid = ndc(&cam, aspect, Vec3::new(0.0, 0.0, -(near_m + far_m) / 2.0)).z;
        assert!(
            z_mid > 0.0 && z_mid < 1.0,
            "mid depth must be inside 0..1: {z_mid}"
        );
    }
}

// AC8: the projection uses the lens FOVs: with hfov = 90° and aspect 16/9 the view point
// (d, 0, −d) maps to NDC x = 1 and (0, 0.5625·d, −d) to NDC y = 1.
#[test]
fn projection_matrix_uses_lens_fields_of_view() {
    let cam = front_camera();
    let aspect = 16.0 / 9.0;
    assert_near(
        ndc(&cam, aspect, Vec3::new(4.0, 0.0, -4.0)).x,
        1.0,
        1e-5,
        "NDC x",
    );
    assert_near(
        ndc(&cam, aspect, Vec3::new(0.0, 0.5625 * 4.0, -4.0)).y,
        1.0,
        1e-5,
        "NDC y",
    );
}
