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
        let _ = points;
        todo!()
    }

    /// Edge lengths along x, y and z (`max - min`).
    pub fn size(&self) -> Vec3 {
        todo!()
    }

    /// The centre point (`(min + max) / 2`).
    pub fn center(&self) -> Vec3 {
        todo!()
    }

    /// The smallest box containing both `self` and `other`.
    pub fn union(&self, other: &Aabb) -> Aabb {
        let _ = other;
        todo!()
    }

    /// Bounds of the 8 transformed corners.
    pub fn transformed(&self, m: &Mat4) -> Aabb {
        let _ = m;
        todo!()
    }

    /// The ground point (bottom centre): `(center.x, min.y, center.z)`.
    pub fn ground_point(&self) -> Vec3 {
        todo!()
    }
}

#[cfg(test)]
mod tests;
