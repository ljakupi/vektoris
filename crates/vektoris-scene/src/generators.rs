//! Set generators: a room with walls, openings, floor and optional ceiling, and a ground
//! plane. Built from the primitives of [`crate::primitives`].

use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

/// A room wall: north = −Z, south = +Z, east = +X, west = −X.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wall {
    /// Wall on the −Z side (part `wall_north`).
    North,
    /// Wall on the +Z side (part `wall_south`).
    South,
    /// Wall on the +X side (part `wall_east`).
    East,
    /// Wall on the −X side (part `wall_west`).
    West,
}

/// Kind of a wall opening; decides the default sill height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningKind {
    /// Door (default sill 0.0 m).
    Door,
    /// Window (default sill 0.9 m).
    Window,
}

/// A rectangular hole in a room wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    /// Wall that holds the opening.
    pub wall: Wall,
    /// Door or window.
    pub kind: OpeningKind,
    /// Offset of the opening centre from the wall centre in metres: toward +X on the
    /// north/south walls, toward +Z on the east/west walls.
    pub offset_m: f32,
    /// Opening width along the wall in metres.
    pub width_m: f32,
    /// Opening height in metres.
    pub height_m: f32,
    /// Height of the bottom edge above the floor in metres; `None`: door 0.0, window 0.9.
    pub sill_m: Option<f32>,
}

/// Options of [`room`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomOptions {
    /// Wall thickness in metres, outside the interior. Default 0.1.
    pub wall_thickness_m: f32,
    /// Whether to build a ceiling. Default `false` (top-down previews see inside).
    pub ceiling: bool,
    /// Floor colour. Default `#8a8a84`.
    pub floor_color: LinearRgb,
    /// Wall colour. Default `#c9c4b8`.
    pub wall_color: LinearRgb,
    /// Ceiling colour. Default `#d9d6cf`.
    pub ceiling_color: LinearRgb,
}

impl Default for RoomOptions {
    /// Thickness 0.1 m, no ceiling, floor `#8a8a84`, walls `#c9c4b8`, ceiling `#d9d6cf`.
    fn default() -> Self {
        todo!("RED #20: RoomOptions::default")
    }
}

/// Builds a room of interior size `size_m` (x × y × z metres) as named parts in
/// room-local coordinates: floor at `y = 0`, interior centred on the origin in x/z.
///
/// # Errors
/// [`GeneratorError::InvalidSize`] for a non-finite or non-positive size or wall
/// thickness, [`GeneratorError::OpeningOutsideWall`] for an opening that does not fit its
/// wall, [`GeneratorError::OverlappingOpenings`] for openings that overlap.
pub fn room(
    size_m: Vec3,
    openings: &[Opening],
    options: &RoomOptions,
) -> Result<Vec<(String, Mesh)>, GeneratorError> {
    let _ = (size_m, openings, options);
    todo!("RED #20: room")
}

/// Builds a ground plane of `size_m[0]` × `size_m[1]` metres (x × z) at `y = 0`, centred
/// on the origin.
///
/// # Errors
/// [`GeneratorError::InvalidSize`] if a size component is not finite or not positive.
pub fn ground(size_m: [f32; 2], color: LinearRgb) -> Result<Mesh, GeneratorError> {
    let _ = (size_m, color);
    todo!("RED #20: ground")
}

/// Why a generator could not build its set.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum GeneratorError {
    /// A size (room size, wall thickness or ground size) is not finite or not positive.
    #[error("invalid size: {reason}")]
    InvalidSize {
        /// Why the size is invalid.
        reason: &'static str,
    },
    /// An opening does not fit inside its wall.
    #[error("opening {index} does not fit its wall: {reason}")]
    OpeningOutsideWall {
        /// Index of the opening in the input slice.
        index: usize,
        /// Why the opening does not fit.
        reason: &'static str,
    },
    /// Two openings on the same wall overlap.
    #[error("openings {a} and {b} overlap")]
    OverlappingOpenings {
        /// Index of the first opening (smaller index).
        a: usize,
        /// Index of the second opening (larger index).
        b: usize,
    },
}

#[cfg(test)]
mod tests;
