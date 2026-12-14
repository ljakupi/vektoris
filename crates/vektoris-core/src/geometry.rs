//! Axis-aligned bounding boxes in metres (see `docs/conventions.md`).

use glam::{Mat4, Vec3};

/// An axis-aligned bounding box in metres, given by its minimum and maximum corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Minimum corner (smallest x, y and z).
    pub min: Vec3,
    /// Maximum corner (largest x, y and z).
    pub max: Vec3,
}

impl Aabb {
    /// The smallest box containing all `points`, or `None` if there are no points.
    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let mut iter = points.into_iter();
        let first = iter.next()?;
        let (min, max) = iter.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
        Some(Self { min, max })
    }

    /// Edge lengths along x, y and z (`max - min`).
    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    /// The centre point (`(min + max) / 2`).
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) / 2.0
    }

    /// The smallest box containing both `self` and `other`.
    pub fn union(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Bounds of the 8 transformed corners.
    pub fn transformed(&self, m: &Mat4) -> Aabb {
        let (lo, hi) = (self.min, self.max);
        let corners = (0..8).map(|i| {
            let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
            m.transform_point3(Vec3::new(
                pick(1, lo.x, hi.x),
                pick(2, lo.y, hi.y),
                pick(4, lo.z, hi.z),
            ))
        });
        Aabb::from_points(corners).unwrap_or(*self)
    }

    /// The ground point (bottom centre): `(center.x, min.y, center.z)`.
    pub fn ground_point(&self) -> Vec3 {
        let c = self.center();
        Vec3::new(c.x, self.min.y, c.z)
    }
}

#[cfg(test)]
mod tests;
