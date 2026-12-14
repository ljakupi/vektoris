//! CPU triangle meshes shared by import, primitives, scene, renderer and validators.

use glam::Vec3;

use crate::color::LinearRgb;
use crate::geometry::Aabb;

/// A valid indexed triangle mesh: positions (metres), unit vertex normals, `u32` triangle
/// indices (counter-clockwise front faces) and one linear base colour.
///
/// Fields are private so every `Mesh` is valid by construction.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    indices: Vec<u32>,
    base_color: LinearRgb,
}

impl Mesh {
    /// Validates the data and computes smooth (area-weighted) vertex normals.
    ///
    /// # Errors
    /// Returns a [`MeshError`] if the mesh is empty, the index count is not a multiple of
    /// three, an index is out of range or a position is not finite.
    pub fn new(
        positions: Vec<Vec3>,
        indices: Vec<u32>,
        base_color: LinearRgb,
    ) -> Result<Self, MeshError> {
        let _ = (positions, indices, base_color);
        todo!()
    }

    /// Validates the given normals (same count as positions, finite, non-zero) and
    /// normalises them.
    ///
    /// # Errors
    /// Returns a [`MeshError`] for the same reasons as [`Mesh::new`], and if the normal
    /// count differs from the position count or a normal is non-finite or zero-length.
    pub fn with_normals(
        positions: Vec<Vec3>,
        normals: Vec<Vec3>,
        indices: Vec<u32>,
        base_color: LinearRgb,
    ) -> Result<Self, MeshError> {
        let _ = (positions, normals, indices, base_color);
        todo!()
    }

    /// Vertex positions in metres.
    pub fn positions(&self) -> &[Vec3] {
        todo!()
    }

    /// Unit vertex normals, one per position.
    pub fn normals(&self) -> &[Vec3] {
        todo!()
    }

    /// Triangle indices, three per triangle.
    pub fn indices(&self) -> &[u32] {
        todo!()
    }

    /// The linear base colour.
    pub fn base_color(&self) -> LinearRgb {
        todo!()
    }

    /// Number of triangles (`indices().len() / 3`).
    pub fn triangle_count(&self) -> usize {
        todo!()
    }

    /// Bounds of all positions.
    pub fn bounds(&self) -> Aabb {
        todo!()
    }

    /// One vertex per triangle corner, each with its face normal.
    pub fn to_flat_shaded(&self) -> Mesh {
        todo!()
    }
}

/// Why mesh data was rejected.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum MeshError {
    /// The mesh has no vertices or no indices.
    #[error("mesh is empty: it needs at least one vertex and one triangle")]
    Empty,
    /// The index count is not a multiple of three.
    #[error("index count {count} is not a multiple of three")]
    IndexCountNotMultipleOfThree {
        /// The number of indices given.
        count: usize,
    },
    /// An index refers to a vertex that does not exist.
    #[error("index {index} is out of range for {vertex_count} vertices")]
    IndexOutOfRange {
        /// The offending index.
        index: u32,
        /// The number of vertices.
        vertex_count: usize,
    },
    /// The normal count differs from the position count.
    #[error("{normals} normals given for {positions} positions")]
    NormalCountMismatch {
        /// The number of normals given.
        normals: usize,
        /// The number of positions given.
        positions: usize,
    },
    /// A position or normal is NaN or infinite.
    #[error("mesh contains a non-finite position or normal")]
    NonFinite,
}

#[cfg(test)]
mod tests;
