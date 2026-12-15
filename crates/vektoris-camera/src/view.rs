//! A view to render from: a perspective [`Camera`] or an orthographic [`OrthoCamera`].

use crate::camera::{Camera, Projection};
use crate::ortho::OrthoCamera;
use vektoris_core::glam::{Mat4, Vec3};

/// A view to render from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum View {
    /// A perspective camera.
    Perspective(Camera),
    /// An orthographic camera.
    Orthographic(OrthoCamera),
}

impl View {
    /// `projection · view` for an output aspect `w / h`.
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        match self {
            Self::Perspective(c) => c.projection_matrix(aspect) * c.view_matrix(),
            Self::Orthographic(c) => c.projection_matrix(aspect) * c.view_matrix(),
        }
    }

    /// Projects a world point to pixel coordinates and view depth, like
    /// [`Camera::project`].
    pub fn project(&self, point: Vec3, width_px: u32, height_px: u32) -> Option<Projection> {
        match self {
            Self::Perspective(c) => c.project(point, width_px, height_px),
            Self::Orthographic(c) => c.project(point, width_px, height_px),
        }
    }
}
