//! Orthographic plan and elevation views (issue #32, AC1–AC4). Pure math.
//!
//! Expected values are computed by hand from the framing rules in the issue. For the
//! reference bounds `[-2, 0, -1]..[2, 1, 1]` (size `(4, 1, 2)`, centre `(0, 0.5, 0)`) at
//! aspect 2 and margin 1:
//! - plan: `half_height_m = max(2 / 2, 4 / (2·2)) = 1`, half width 2, position
//!   `(0, 2, 0)`, near 0.5, far `1 + 1.5 = 2.5`;
//! - elevation: `half_height_m = max(1 / 2, 2 / (2·2)) = 0.5`, half width 1, position
//!   `(3, 0.5, 0)`, near 0.5, far `4 + 1.5 = 5.5`.

use vektoris_camera::{Camera, CameraError, Lens, MIN_HALF_HEIGHT_M, OrthoCamera, View};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Vec2, Vec3};

const W: u32 = 200;
const H: u32 = 100;
const ASPECT: f32 = 2.0;
const PX_TOL: f32 = 1e-3;

fn bounds() -> Aabb {
    Aabb {
        min: Vec3::new(-2.0, 0.0, -1.0),
        max: Vec3::new(2.0, 1.0, 1.0),
    }
}

fn plan() -> OrthoCamera {
    OrthoCamera::plan(&bounds(), ASPECT, 1.0).expect("valid plan framing")
}

fn elevation() -> OrthoCamera {
    OrthoCamera::elevation(&bounds(), ASPECT, 1.0).expect("valid elevation framing")
}

fn assert_vec2_near(got: Vec2, want: Vec2, tol: f32, what: &str) {
    assert!(
        (got - want).abs().max_element() <= tol,
        "{what}: got {got}, expected {want} ±{tol}"
    );
}

fn assert_vec3_near(got: Vec3, want: Vec3, tol: f32, what: &str) {
    assert!(
        (got - want).abs().max_element() <= tol,
        "{what}: got {got}, expected {want} ±{tol}"
    );
}

fn assert_near(got: f32, want: f32, tol: f32, what: &str) {
    assert!(
        (got - want).abs() <= tol,
        "{what}: got {got}, expected {want} ±{tol}"
    );
}

fn pixel(cam: &OrthoCamera, p: Vec3) -> Vec2 {
    cam.project(p, W, H)
        .unwrap_or_else(|| panic!("{p} should be in front of the camera"))
        .pixel
}

// ---------------------------------------------------------------------------------------
// AC1: plan projection
// ---------------------------------------------------------------------------------------

// AC1: the plan view maps the bounds' top-left-north corner to (0, 0), the opposite
// corner to (200, 100) and the centre to (100, 50).
#[test]
fn plan_projects_bounds_corners_and_centre() {
    let cam = plan();
    assert_vec2_near(
        pixel(&cam, Vec3::new(-2.0, 1.0, -1.0)),
        Vec2::new(0.0, 0.0),
        PX_TOL,
        "(-2, 1, -1)",
    );
    assert_vec2_near(
        pixel(&cam, Vec3::new(2.0, 0.0, 1.0)),
        Vec2::new(200.0, 100.0),
        PX_TOL,
        "(2, 0, 1)",
    );
    assert_vec2_near(
        pixel(&cam, Vec3::new(0.0, 0.5, 0.0)),
        Vec2::new(100.0, 50.0),
        PX_TOL,
        "(0, 0.5, 0)",
    );
    // Image right = +X, image up = −Z: (2, 0, -1) is the top-right corner.
    assert_vec2_near(
        pixel(&cam, Vec3::new(2.0, 0.0, -1.0)),
        Vec2::new(200.0, 0.0),
        PX_TOL,
        "(2, 0, -1)",
    );
}

// AC1: the plan camera looks straight down.
#[test]
fn plan_forward_is_negative_y() {
    assert_vec3_near(plan().forward(), Vec3::NEG_Y, 1e-6, "plan forward");
}

// AC1 (framing values in the scope): position, clip planes, half height and basis.
#[test]
fn plan_framing_values() {
    let cam = plan();
    assert_vec3_near(
        cam.position,
        Vec3::new(0.0, 2.0, 0.0),
        1e-6,
        "plan position",
    );
    assert_near(cam.near_m, 0.5, 1e-6, "plan near_m");
    assert_near(cam.far_m, 2.5, 1e-6, "plan far_m");
    assert_near(cam.half_height_m, 1.0, 1e-6, "plan half_height_m");
    // Basis columns (right, up, back) = (+X, −Z, +Y).
    assert_vec3_near(cam.rotation * Vec3::X, Vec3::X, 1e-6, "plan right");
    assert_vec3_near(cam.rotation * Vec3::Y, Vec3::NEG_Z, 1e-6, "plan up");
    assert_vec3_near(cam.rotation * Vec3::Z, Vec3::Y, 1e-6, "plan back");
}

// AC1 (projection contract): depth_m is the distance along the view direction, and
// points behind the camera give None.
#[test]
fn plan_depth_and_behind_camera() {
    let cam = plan();
    let top = cam
        .project(Vec3::new(-2.0, 1.0, -1.0), W, H)
        .expect("in front");
    assert_near(top.depth_m, 1.0, 1e-5, "depth of a point at y = 1");
    let bottom = cam
        .project(Vec3::new(2.0, 0.0, 1.0), W, H)
        .expect("in front");
    assert_near(bottom.depth_m, 2.0, 1e-5, "depth of a point at y = 0");
    assert_eq!(
        cam.project(Vec3::new(0.0, 3.0, 0.0), W, H),
        None,
        "a point above the plan camera is behind it"
    );
    assert_eq!(
        cam.project(Vec3::new(0.0, 2.0, 0.0), W, H),
        None,
        "a point at depth 0 is not in front"
    );
}

// ---------------------------------------------------------------------------------------
// AC2: elevation projection
// ---------------------------------------------------------------------------------------

// AC2: the elevation maps (x, 1, 1) to (0, 0) and (x, 0, -1) to (200, 100) for any x in
// the bounds.
#[test]
fn elevation_projects_bounds_corners_for_any_x() {
    let cam = elevation();
    for x in [-2.0, -0.75, 0.0, 1.3, 2.0] {
        assert_vec2_near(
            pixel(&cam, Vec3::new(x, 1.0, 1.0)),
            Vec2::new(0.0, 0.0),
            PX_TOL,
            &format!("({x}, 1, 1)"),
        );
        assert_vec2_near(
            pixel(&cam, Vec3::new(x, 0.0, -1.0)),
            Vec2::new(200.0, 100.0),
            PX_TOL,
            &format!("({x}, 0, -1)"),
        );
        assert_vec2_near(
            pixel(&cam, Vec3::new(x, 0.5, 0.0)),
            Vec2::new(100.0, 50.0),
            PX_TOL,
            &format!("({x}, 0.5, 0)"),
        );
    }
}

// AC2: the elevation looks along −X.
#[test]
fn elevation_forward_is_negative_x() {
    assert_vec3_near(
        elevation().forward(),
        Vec3::NEG_X,
        1e-6,
        "elevation forward",
    );
}

// AC2 (framing values in the scope): position, clip planes, half height, basis, depth.
#[test]
fn elevation_framing_values() {
    let cam = elevation();
    assert_vec3_near(
        cam.position,
        Vec3::new(3.0, 0.5, 0.0),
        1e-6,
        "elevation position",
    );
    assert_near(cam.near_m, 0.5, 1e-6, "elevation near_m");
    assert_near(cam.far_m, 5.5, 1e-6, "elevation far_m");
    assert_near(cam.half_height_m, 0.5, 1e-6, "elevation half_height_m");
    // Basis columns (right, up, back) = (−Z, +Y, +X).
    assert_vec3_near(cam.rotation * Vec3::X, Vec3::NEG_Z, 1e-6, "elevation right");
    assert_vec3_near(cam.rotation * Vec3::Y, Vec3::Y, 1e-6, "elevation up");
    assert_vec3_near(cam.rotation * Vec3::Z, Vec3::X, 1e-6, "elevation back");
    let near_side = cam
        .project(Vec3::new(2.0, 0.5, 0.0), W, H)
        .expect("in front");
    assert_near(near_side.depth_m, 1.0, 1e-5, "depth at x = 2");
    let far_side = cam
        .project(Vec3::new(-2.0, 0.5, 0.0), W, H)
        .expect("in front");
    assert_near(far_side.depth_m, 5.0, 1e-5, "depth at x = -2");
}

// ---------------------------------------------------------------------------------------
// AC3: framing rules
// ---------------------------------------------------------------------------------------

// AC3: margin 1.5 gives 1.5× the margin-1 half height (plan 1 → 1.5, elevation 0.5 → 0.75).
#[test]
fn margin_scales_half_height() {
    let plan15 = OrthoCamera::plan(&bounds(), ASPECT, 1.5).expect("plan");
    assert_near(
        plan15.half_height_m,
        1.5,
        1e-6,
        "plan half height, margin 1.5",
    );
    let elev15 = OrthoCamera::elevation(&bounds(), ASPECT, 1.5).expect("elevation");
    assert_near(
        elev15.half_height_m,
        0.75,
        1e-6,
        "elevation half height, margin 1.5",
    );
}

// AC3: a margin below 1 is treated as 1.
#[test]
fn margin_below_one_is_treated_as_one() {
    let plan05 = OrthoCamera::plan(&bounds(), ASPECT, 0.5).expect("plan");
    assert_near(
        plan05.half_height_m,
        1.0,
        1e-6,
        "plan half height, margin 0.5",
    );
    let elev05 = OrthoCamera::elevation(&bounds(), ASPECT, 0.5).expect("elevation");
    assert_near(
        elev05.half_height_m,
        0.5,
        1e-6,
        "elevation half height, margin 0.5",
    );
}

// AC3: the wider of the two extents decides the half height (aspect 1 on the same
// bounds: plan max(1, 4/2) = 2; elevation max(0.5, 2/2) = 1).
#[test]
fn half_height_fits_width_at_narrow_aspect() {
    let plan1 = OrthoCamera::plan(&bounds(), 1.0, 1.0).expect("plan");
    assert_near(plan1.half_height_m, 2.0, 1e-6, "plan half height, aspect 1");
    let elev1 = OrthoCamera::elevation(&bounds(), 1.0, 1.0).expect("elevation");
    assert_near(
        elev1.half_height_m,
        1.0,
        1e-6,
        "elevation half height, aspect 1",
    );
}

// AC3: zero-size bounds give the minimum half height.
#[test]
fn zero_size_bounds_give_min_half_height() {
    assert_eq!(MIN_HALF_HEIGHT_M, 0.5, "MIN_HALF_HEIGHT_M from the issue");
    let point = Aabb {
        min: Vec3::new(1.0, 2.0, 3.0),
        max: Vec3::new(1.0, 2.0, 3.0),
    };
    let p = OrthoCamera::plan(&point, ASPECT, 1.0).expect("plan of a point");
    assert_eq!(p.half_height_m, MIN_HALF_HEIGHT_M, "plan half height");
    let e = OrthoCamera::elevation(&point, ASPECT, 1.0).expect("elevation of a point");
    assert_eq!(e.half_height_m, MIN_HALF_HEIGHT_M, "elevation half height");
}

// AC3: aspect 0 (and other non-finite or non-positive aspects) is rejected.
#[test]
fn invalid_aspect_is_rejected() {
    for aspect in [0.0, -1.0, f32::INFINITY] {
        assert_eq!(
            OrthoCamera::plan(&bounds(), aspect, 1.0),
            Err(CameraError::InvalidAspect { aspect }),
            "plan, aspect {aspect}"
        );
        assert_eq!(
            OrthoCamera::elevation(&bounds(), aspect, 1.0),
            Err(CameraError::InvalidAspect { aspect }),
            "elevation, aspect {aspect}"
        );
    }
    // NaN != NaN, so match the variant.
    assert!(matches!(
        OrthoCamera::plan(&bounds(), f32::NAN, 1.0),
        Err(CameraError::InvalidAspect { aspect }) if aspect.is_nan()
    ));
    assert!(matches!(
        OrthoCamera::elevation(&bounds(), f32::NAN, 1.0),
        Err(CameraError::InvalidAspect { aspect }) if aspect.is_nan()
    ));
}

// AC3: bounds with a NaN (or infinite) component are rejected.
#[test]
fn non_finite_bounds_are_rejected() {
    let mut nan_min = bounds();
    nan_min.min.y = f32::NAN;
    let mut nan_max = bounds();
    nan_max.max.z = f32::NAN;
    let mut inf_max = bounds();
    inf_max.max.x = f32::INFINITY;
    for (b, what) in [
        (nan_min, "NaN min.y"),
        (nan_max, "NaN max.z"),
        (inf_max, "inf max.x"),
    ] {
        assert_eq!(
            OrthoCamera::plan(&b, ASPECT, 1.0),
            Err(CameraError::DegenerateLookAt),
            "plan, {what}"
        );
        assert_eq!(
            OrthoCamera::elevation(&b, ASPECT, 1.0),
            Err(CameraError::DegenerateLookAt),
            "elevation, {what}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC4: matrices agree with project
// ---------------------------------------------------------------------------------------

/// Five points inside the reference bounds.
fn inside_points() -> [Vec3; 5] {
    [
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::new(-1.5, 0.2, 0.7),
        Vec3::new(1.9, 0.9, -0.8),
        Vec3::new(-0.3, 0.05, -0.95),
        Vec3::new(1.2, 0.6, 0.4),
    ]
}

/// Maps `p` through `view_proj` to NDC (with perspective divide) and returns the pixel
/// (`x = (1 + ndc.x)/2 · w`, `y = (1 − ndc.y)/2 · h`) and NDC depth.
fn ndc_pixel(view_proj: Mat4, p: Vec3) -> (Vec2, f32) {
    let clip = view_proj * p.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    (
        Vec2::new(
            (1.0 + ndc.x) * 0.5 * W as f32,
            (1.0 - ndc.y) * 0.5 * H as f32,
        ),
        ndc.z,
    )
}

fn assert_matrix_matches_project(
    view_proj: Mat4,
    project: impl Fn(Vec3) -> Option<Vec2>,
    what: &str,
) {
    for p in inside_points() {
        let (px, z) = ndc_pixel(view_proj, p);
        let want = project(p).unwrap_or_else(|| panic!("{what}: {p} should be in front"));
        assert_vec2_near(
            px,
            want,
            PX_TOL,
            &format!("{what}: matrix vs project at {p}"),
        );
        assert!(
            (0.0..=1.0).contains(&z),
            "{what}: NDC depth {z} of {p} is outside [0, 1]"
        );
    }
}

// AC4: plan projection_matrix · view_matrix agrees with project; depth is in [0, 1].
#[test]
fn plan_matrices_agree_with_project() {
    let cam = plan();
    let vp = cam.projection_matrix(ASPECT) * cam.view_matrix();
    assert_matrix_matches_project(vp, |p| cam.project(p, W, H).map(|q| q.pixel), "plan");
    // Depth 0..1 maps near (0.5) → 0 and far (2.5) → 1 linearly: the top of the bounds
    // (view depth 1) → 0.25, the bottom (view depth 2) → 0.75.
    assert_near(
        ndc_pixel(vp, Vec3::new(0.0, 1.0, 0.0)).1,
        0.25,
        1e-5,
        "NDC z at y = 1",
    );
    assert_near(
        ndc_pixel(vp, Vec3::new(0.0, 0.0, 0.0)).1,
        0.75,
        1e-5,
        "NDC z at y = 0",
    );
}

// AC4: elevation projection_matrix · view_matrix agrees with project.
#[test]
fn elevation_matrices_agree_with_project() {
    let cam = elevation();
    let vp = cam.projection_matrix(ASPECT) * cam.view_matrix();
    assert_matrix_matches_project(vp, |p| cam.project(p, W, H).map(|q| q.pixel), "elevation");
}

// AC4: View::Orthographic gives the same view_projection and projection as its camera.
#[test]
fn orthographic_view_agrees_with_project() {
    for (cam, what) in [(plan(), "plan view"), (elevation(), "elevation view")] {
        let view = View::Orthographic(cam);
        assert_matrix_matches_project(
            view.view_projection(ASPECT),
            |p| view.project(p, W, H).map(|q| q.pixel),
            what,
        );
        for p in inside_points() {
            assert_eq!(
                view.project(p, W, H),
                cam.project(p, W, H),
                "{what}: View::project equals OrthoCamera::project at {p}"
            );
        }
    }
}

// AC4: View::Perspective's view_projection agrees with its project, which is
// Camera::project.
#[test]
fn perspective_view_agrees_with_project() {
    let camera = Camera::look_at(
        Vec3::new(5.0, 3.0, 6.0),
        Vec3::new(0.0, 0.5, 0.0),
        Lens::default(),
    )
    .expect("valid camera");
    let view = View::Perspective(camera);
    assert_matrix_matches_project(
        view.view_projection(ASPECT),
        |p| view.project(p, W, H).map(|q| q.pixel),
        "perspective view",
    );
    for p in inside_points() {
        assert_eq!(
            view.project(p, W, H),
            camera.project(p, W, H),
            "View::project equals Camera::project at {p}"
        );
    }
}
