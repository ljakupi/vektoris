//! Tests for `Aabb` (issue #3, criteria 1 and 2).

use super::Aabb;
use glam::{Mat4, Vec3};

fn assert_vec_near(actual: Vec3, expected: Vec3, eps: f32) {
    assert!(
        (actual - expected).abs().max_element() <= eps,
        "expected {expected:?}, got {actual:?} (eps {eps})"
    );
}

fn unit_cube() -> Aabb {
    Aabb {
        min: Vec3::splat(-0.5),
        max: Vec3::splat(0.5),
    }
}

// AC1: the 8 corners of a box (in scrambled order) give exactly that box.
#[test]
fn from_points_of_box_corners_gives_the_box() {
    let (lo, hi) = (Vec3::new(-1.0, 0.0, 2.0), Vec3::new(3.0, 5.0, 4.0));
    let corners = [
        Vec3::new(hi.x, lo.y, hi.z),
        Vec3::new(lo.x, hi.y, lo.z),
        Vec3::new(hi.x, hi.y, hi.z),
        Vec3::new(lo.x, lo.y, hi.z),
        Vec3::new(hi.x, hi.y, lo.z),
        Vec3::new(lo.x, lo.y, lo.z),
        Vec3::new(lo.x, hi.y, hi.z),
        Vec3::new(hi.x, lo.y, lo.z),
    ];
    assert_eq!(Aabb::from_points(corners), Some(Aabb { min: lo, max: hi }));
}

// AC1: interior points do not change the box; a single point gives a degenerate box.
#[test]
fn from_points_ignores_interior_points_and_handles_one_point() {
    let points = vec![
        Vec3::new(0.5, 0.5, 0.5),
        Vec3::new(-2.0, 1.0, 0.0),
        Vec3::new(1.0, -3.0, 0.25),
        Vec3::new(0.0, 0.0, 7.0),
    ];
    assert_eq!(
        Aabb::from_points(points),
        Some(Aabb {
            min: Vec3::new(-2.0, -3.0, 0.0),
            max: Vec3::new(1.0, 1.0, 7.0),
        })
    );
    let p = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(Aabb::from_points([p]), Some(Aabb { min: p, max: p }));
}

// AC1: empty input gives None.
#[test]
fn from_points_of_nothing_is_none() {
    assert_eq!(Aabb::from_points(Vec::<Vec3>::new()), None);
    assert_eq!(Aabb::from_points(std::iter::empty()), None);
}

// AC1: size, center and ground point for a hand-computed box.
#[test]
fn size_center_and_ground_point() {
    let b = Aabb {
        min: Vec3::new(-1.0, 0.5, 2.0),
        max: Vec3::new(3.0, 2.5, 5.0),
    };
    assert_eq!(b.size(), Vec3::new(4.0, 2.0, 3.0));
    assert_eq!(b.center(), Vec3::new(1.0, 1.5, 3.5));
    // Ground point: centre x/z, min y.
    assert_eq!(b.ground_point(), Vec3::new(1.0, 0.5, 3.5));
}

// AC1: union of overlapping and disjoint boxes, and union is symmetric.
#[test]
fn union_of_boxes() {
    let a = Aabb {
        min: Vec3::new(0.0, 0.0, 0.0),
        max: Vec3::new(1.0, 2.0, 1.0),
    };
    let b = Aabb {
        min: Vec3::new(-1.0, 1.0, 3.0),
        max: Vec3::new(0.5, 4.0, 5.0),
    };
    let expected = Aabb {
        min: Vec3::new(-1.0, 0.0, 0.0),
        max: Vec3::new(1.0, 4.0, 5.0),
    };
    assert_eq!(a.union(&b), expected);
    assert_eq!(b.union(&a), expected);
    // A box contained in another leaves it unchanged.
    let inner = Aabb {
        min: Vec3::splat(0.25),
        max: Vec3::splat(0.75),
    };
    assert_eq!(a.union(&inner), a);
}

// AC2: a 45 degree yaw of the unit cube gives x/z extents of +-sqrt(2)/2, y unchanged.
#[test]
fn transformed_by_45_degree_yaw() {
    let r = Mat4::from_rotation_y(45.0_f32.to_radians());
    let t = unit_cube().transformed(&r);
    let h = std::f32::consts::SQRT_2 / 2.0;
    assert_vec_near(t.min, Vec3::new(-h, -0.5, -h), 1e-5);
    assert_vec_near(t.max, Vec3::new(h, 0.5, h), 1e-5);
}

// AC2: a translation shifts min and max.
#[test]
fn transformed_by_translation_shifts_bounds() {
    let b = Aabb {
        min: Vec3::new(-1.0, 0.0, 2.0),
        max: Vec3::new(3.0, 5.0, 4.0),
    };
    let m = Mat4::from_translation(Vec3::new(10.0, -2.0, 0.5));
    let t = b.transformed(&m);
    assert_vec_near(t.min, Vec3::new(9.0, -2.0, 2.5), 1e-5);
    assert_vec_near(t.max, Vec3::new(13.0, 3.0, 4.5), 1e-5);
}

// AC2: yaw then translation: rotated extents around the translated centre.
#[test]
fn transformed_by_yaw_and_translation() {
    let m = Mat4::from_translation(Vec3::new(2.0, 1.0, -3.0))
        * Mat4::from_rotation_y(45.0_f32.to_radians());
    let t = unit_cube().transformed(&m);
    let h = std::f32::consts::SQRT_2 / 2.0;
    assert_vec_near(t.min, Vec3::new(2.0 - h, 0.5, -3.0 - h), 1e-5);
    assert_vec_near(t.max, Vec3::new(2.0 + h, 1.5, -3.0 + h), 1e-5);
}
