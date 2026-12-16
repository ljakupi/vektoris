//! CPU triangle meshes shared by import, primitives, scene, renderer and validators.

use glam::{Mat4, Vec3};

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
        validate(&positions, &indices)?;
        let mut sums = vec![Vec3::ZERO; positions.len()];
        for tri in indices.as_chunks::<3>().0.iter() {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            // The cross product's length is twice the triangle area: area weighting.
            let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
            sums[a] += n;
            sums[b] += n;
            sums[c] += n;
        }
        let normals = sums.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect();
        Ok(Self {
            positions,
            normals,
            indices,
            base_color,
        })
    }

    /// Validates the given normals (same count as positions, finite, non-zero) and
    /// normalises them.
    ///
    /// # Errors
    /// Returns a [`MeshError`] for the same reasons as [`Mesh::new`], and if the normal
    /// count differs from the position count, or a normal is non-finite or zero-length
    /// (zero-length normals are reported as [`MeshError::NonFinite`]).
    pub fn with_normals(
        positions: Vec<Vec3>,
        normals: Vec<Vec3>,
        indices: Vec<u32>,
        base_color: LinearRgb,
    ) -> Result<Self, MeshError> {
        validate(&positions, &indices)?;
        if normals.len() != positions.len() {
            return Err(MeshError::NormalCountMismatch {
                normals: normals.len(),
                positions: positions.len(),
            });
        }
        let normals = normals
            .into_iter()
            .map(|n| {
                if n.is_finite() && n.length_squared() > 0.0 {
                    let unit = n.normalize();
                    if unit.is_finite() {
                        return Ok(unit);
                    }
                }
                Err(MeshError::NonFinite)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            positions,
            normals,
            indices,
            base_color,
        })
    }

    /// Vertex positions in metres.
    pub fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    /// Unit vertex normals, one per position.
    pub fn normals(&self) -> &[Vec3] {
        &self.normals
    }

    /// Triangle indices, three per triangle.
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// The linear base colour.
    pub fn base_color(&self) -> LinearRgb {
        self.base_color
    }

    /// Number of triangles (`indices().len() / 3`).
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Bounds of all positions.
    pub fn bounds(&self) -> Aabb {
        Aabb::from_points(self.positions.iter().copied())
            .expect("a Mesh always has at least one vertex")
    }

    /// Bounds of all positions after transforming them by `m`.
    pub fn transformed_bounds(&self, m: &Mat4) -> Aabb {
        Aabb::from_points(self.positions.iter().map(|&p| m.transform_point3(p)))
            .expect("a Mesh always has at least one vertex")
    }

    /// One vertex per triangle corner, each with its face normal.
    pub fn to_flat_shaded(&self) -> Mesh {
        let mut positions = Vec::with_capacity(self.indices.len());
        let mut normals = Vec::with_capacity(self.indices.len());
        for tri in self.indices.as_chunks::<3>().0.iter() {
            let [a, b, c] = [
                self.positions[tri[0] as usize],
                self.positions[tri[1] as usize],
                self.positions[tri[2] as usize],
            ];
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            positions.extend([a, b, c]);
            normals.extend([n, n, n]);
        }
        let indices = (0..positions.len() as u32).collect();
        Mesh {
            positions,
            normals,
            indices,
            base_color: self.base_color,
        }
    }
}

fn validate(positions: &[Vec3], indices: &[u32]) -> Result<(), MeshError> {
    if positions.is_empty() || indices.is_empty() {
        return Err(MeshError::Empty);
    }
    if !indices.len().is_multiple_of(3) {
        return Err(MeshError::IndexCountNotMultipleOfThree {
            count: indices.len(),
        });
    }
    if let Some(&index) = indices.iter().find(|&&i| i as usize >= positions.len()) {
        return Err(MeshError::IndexOutOfRange {
            index,
            vertex_count: positions.len(),
        });
    }
    if positions.iter().any(|p| !p.is_finite()) {
        return Err(MeshError::NonFinite);
    }
    Ok(())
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
