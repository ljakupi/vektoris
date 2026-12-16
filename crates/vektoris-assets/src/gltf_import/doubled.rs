//! Removal of doubled triangles: surfaces stored twice with opposite winding.
//!
//! Some models contain every triangle of a closed surface twice, once per side. The two
//! layers cancel out in inside/outside tests, so such a model would never count as filled.
//! A glTF mesh is cleaned only if what remains is closed; doubled sheets that stay open
//! (cartons, buckets, tents) are kept unchanged, otherwise they would count as filled.

use std::collections::BTreeMap;

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;

use super::{geometry_is_valid, texture};

/// Geometry of one future mesh, before normals are computed.
pub(super) struct Piece {
    /// Vertex positions in metres.
    pub(super) positions: Vec<Vec3>,
    /// Vertex normals, if the file has them.
    pub(super) normals: Option<Vec<Vec3>>,
    /// Triangle indices, three per triangle.
    pub(super) indices: Vec<u32>,
    /// Linear base colour of the mesh.
    pub(super) color: LinearRgb,
}

/// A position in units of 1e-5 m, so that equal positions compare equal.
type Key = [i64; 3];

/// A directed edge between two positions.
type Edge = (Key, Key);

/// The three corners of a triangle, starting at the smallest one, winding kept.
type Corners = [Key; 3];

/// Rounds a position to 1e-5 m.
fn key(p: Vec3) -> Key {
    p.to_array().map(|v| (f64::from(v) * 1e5).round() as i64)
}

/// The corners of a triangle, rotated so that the smallest comes first. Two triangles with
/// the same positions and the same winding give the same corners.
fn corners(piece: &Piece, triangle: &[u32; 3]) -> Corners {
    let k = triangle.map(|i| key(piece.positions[i as usize]));
    let first = (0..3).min_by_key(|&i| k[i]).unwrap_or(0);
    [k[first], k[(first + 1) % 3], k[(first + 2) % 3]]
}

/// Whether the triangle has three distinct positions.
fn is_proper(c: &Corners) -> bool {
    c[0] != c[1] && c[1] != c[2] && c[2] != c[0]
}

/// The same triangle with opposite winding.
fn reversed(c: &Corners) -> Corners {
    [c[0], c[2], c[1]]
}

/// Whether every directed edge occurs as often as its opposite.
fn is_closed(edges: &BTreeMap<Edge, i64>) -> bool {
    edges
        .iter()
        .all(|(&(from, to), n)| edges.get(&(to, from)) == Some(n))
}

/// Which triangles of each piece to keep.
struct Selection {
    /// Per piece, the numbers of the kept triangles in order.
    kept: Vec<Vec<usize>>,
    /// Whether any triangle was dropped.
    dropped: bool,
    /// Whether the kept triangles form a closed surface.
    closed: bool,
}

/// Drops, for each triangle that has an earlier kept partner (same positions, opposite
/// winding), the later one. Pieces are taken in order, so the partner that is drawn first
/// stays. Layers are paired one by one: of A, reversed A, A the first two cancel and the
/// third A stays (the result is then open and the mesh is left unchanged).
fn select(pieces: &[Piece]) -> Selection {
    // Kept triangles that have no dropped partner yet, counted by their corners.
    let mut unpaired: BTreeMap<Corners, usize> = BTreeMap::new();
    let mut edges: BTreeMap<Edge, i64> = BTreeMap::new();
    let mut kept = Vec::with_capacity(pieces.len());
    let mut dropped = false;
    for piece in pieces {
        let mut kept_here = Vec::new();
        for (number, triangle) in piece.indices.as_chunks::<3>().0.iter().enumerate() {
            let c = corners(piece, triangle);
            if is_proper(&c) {
                if let Some(count) = unpaired.get_mut(&reversed(&c)).filter(|n| **n > 0) {
                    *count -= 1;
                    dropped = true;
                    continue;
                }
                *unpaired.entry(c).or_insert(0) += 1;
            }
            for (from, to) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                if from != to {
                    *edges.entry((from, to)).or_insert(0) += 1;
                }
            }
            kept_here.push(number);
        }
        kept.push(kept_here);
    }
    Selection {
        kept,
        dropped,
        closed: is_closed(&edges),
    }
}

/// Whether the geometry of every piece is valid and finite. Invalid data is left for mesh
/// construction to report.
fn all_valid(pieces: &[Piece]) -> bool {
    pieces.iter().all(|p| {
        geometry_is_valid(&p.positions, p.normals.as_deref(), &p.indices)
            && p.positions.iter().all(|v| v.is_finite())
    })
}

/// Removes doubled triangles from the pieces of one glTF mesh (all its primitives), if what
/// remains is closed; otherwise returns the pieces unchanged.
///
/// Of each pair with the same three positions (rounded to 1e-5 m) and opposite winding the
/// triangle that comes first in `pieces` stays, so its colour stays. Triangles with the
/// same winding are not touched. A piece that loses all its triangles is removed.
pub(super) fn remove_doubled(pieces: Vec<Piece>) -> Vec<Piece> {
    if !all_valid(&pieces) {
        return pieces;
    }
    let selection = select(&pieces);
    if !selection.dropped || !selection.closed {
        return pieces;
    }
    pieces
        .into_iter()
        .zip(selection.kept)
        .filter(|(_, kept)| !kept.is_empty())
        .map(|(piece, kept)| keep_triangles(piece, &kept))
        .collect()
}

/// The piece with only the given triangles (and the vertices they use).
fn keep_triangles(piece: Piece, kept: &[usize]) -> Piece {
    if kept.len() * 3 == piece.indices.len() {
        return piece;
    }
    let (positions, normals, indices) = texture::sub_mesh(
        &piece.positions,
        piece.normals.as_deref(),
        &piece.indices,
        kept,
    );
    Piece {
        positions,
        normals,
        indices,
        color: piece.color,
    }
}
