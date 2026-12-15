//! Set generators: a room with walls, openings, floor and optional ceiling, and a ground
//! plane. Built from the primitives of [`crate::primitives`].

use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

use crate::primitives::{Primitive, primitive_mesh};
use crate::scene::NodeRole;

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

/// Default wall, floor and ceiling thickness in metres.
const DEFAULT_THICKNESS_M: f32 = 0.1;
/// Default sill of a window in metres.
const WINDOW_SILL_M: f32 = 0.9;

fn srgb(hex: &str) -> LinearRgb {
    LinearRgb::from(
        hex.parse::<Srgb8>()
            .expect("built-in default colours are valid hex"),
    )
}

impl Default for RoomOptions {
    /// Thickness 0.1 m, no ceiling, floor `#8a8a84`, walls `#c9c4b8`, ceiling `#d9d6cf`.
    fn default() -> Self {
        Self {
            wall_thickness_m: DEFAULT_THICKNESS_M,
            ceiling: false,
            floor_color: srgb("#8a8a84"),
            wall_color: srgb("#c9c4b8"),
            ceiling_color: srgb("#d9d6cf"),
        }
    }
}

/// An opening resolved to wall-local rectangle coordinates.
#[derive(Debug, Clone, Copy)]
struct Rect {
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
}

fn positive(v: f32) -> bool {
    v.is_finite() && v > 0.0
}

/// An axis-aligned box piece: size, centre in x/z and the y of its bottom face.
struct Piece {
    size: Vec3,
    centre_xz: [f32; 2],
    y0: f32,
}

/// Merges box pieces into one mesh.
fn merge(pieces: &[Piece], color: LinearRgb) -> Result<Mesh, GeneratorError> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for piece in pieces {
        let b = primitive_mesh(Primitive::Box, piece.size, color).map_err(|_| {
            GeneratorError::InvalidSize {
                reason: "a generated part has a degenerate size",
            }
        })?;
        let base = u32::try_from(positions.len()).map_err(|_| GeneratorError::InvalidSize {
            reason: "generated part has too many vertices",
        })?;
        let offset = Vec3::new(piece.centre_xz[0], piece.y0, piece.centre_xz[1]);
        positions.extend(b.positions().iter().map(|p| *p + offset));
        normals.extend_from_slice(b.normals());
        indices.extend(b.indices().iter().map(|i| i + base));
    }
    Mesh::with_normals(positions, normals, indices, color).map_err(|_| {
        GeneratorError::InvalidSize {
            reason: "generated part is not a valid mesh",
        }
    })
}

/// Splits one wall into boxes around its openings. `u` runs along the wall (x for
/// north/south, z for east/west) over `[u_lo, u_hi]`; `v` is the height in `[0, height]`.
fn wall_pieces(
    wall: Wall,
    u_lo: f32,
    u_hi: f32,
    height: f32,
    thickness: f32,
    interior: Vec3,
    rects: &[Rect],
) -> Vec<Piece> {
    let mut cuts = vec![u_lo, u_hi];
    for r in rects {
        cuts.push(r.u0);
        cuts.push(r.u1);
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    // Centre of the wall slab across its thickness.
    let across = match wall {
        Wall::North => -(interior.z / 2.0 + thickness / 2.0),
        Wall::South => interior.z / 2.0 + thickness / 2.0,
        Wall::East => interior.x / 2.0 + thickness / 2.0,
        Wall::West => -(interior.x / 2.0 + thickness / 2.0),
    };
    let along_x = matches!(wall, Wall::North | Wall::South);
    let mut pieces = Vec::new();
    let mut push = |a: f32, b: f32, v0: f32, v1: f32| {
        if b - a <= 0.0 || v1 - v0 <= 0.0 {
            return;
        }
        let mid = (a + b) / 2.0;
        let (size, centre_xz) = if along_x {
            (Vec3::new(b - a, v1 - v0, thickness), [mid, across])
        } else {
            (Vec3::new(thickness, v1 - v0, b - a), [across, mid])
        };
        pieces.push(Piece {
            size,
            centre_xz,
            y0: v0,
        });
    };
    for strip in cuts.windows(2) {
        let (a, b) = (strip[0], strip[1]);
        let mut holes: Vec<(f32, f32)> = rects
            .iter()
            .filter(|r| r.u0 <= a && r.u1 >= b)
            .map(|r| (r.v0, r.v1))
            .collect();
        holes.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut cursor = 0.0_f32;
        for (v0, v1) in holes {
            push(a, b, cursor, v0.min(height));
            cursor = cursor.max(v1);
        }
        push(a, b, cursor, height);
    }
    pieces
}

/// Builds a room of interior size `size_m` (x × y × z metres) as named parts in
/// room-local coordinates: floor at `y = 0`, interior centred on the origin in x/z.
///
/// Parts, in order: `floor`, `wall_north`, `wall_south`, `wall_east`, `wall_west`, then
/// `ceiling` when enabled. Walls stand outside the interior and meet at the corners.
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
    if !positive(size_m.x) || !positive(size_m.y) || !positive(size_m.z) {
        return Err(GeneratorError::InvalidSize {
            reason: "room size components must be finite and greater than 0",
        });
    }
    let t = options.wall_thickness_m;
    if !positive(t) {
        return Err(GeneratorError::InvalidSize {
            reason: "wall thickness must be finite and greater than 0",
        });
    }

    let mut resolved: Vec<(Wall, Rect)> = Vec::with_capacity(openings.len());
    for (index, o) in openings.iter().enumerate() {
        let outside = |reason: &'static str| GeneratorError::OpeningOutsideWall { index, reason };
        let sill = o.sill_m.unwrap_or(match o.kind {
            OpeningKind::Door => 0.0,
            OpeningKind::Window => WINDOW_SILL_M,
        });
        if !(o.offset_m.is_finite() && o.width_m.is_finite() && o.height_m.is_finite())
            || !sill.is_finite()
        {
            return Err(outside("opening values must be finite"));
        }
        if o.width_m <= 0.0 || o.height_m <= 0.0 {
            return Err(outside("opening width and height must be greater than 0"));
        }
        if sill < 0.0 {
            return Err(outside("opening sill must not be negative"));
        }
        let length = match o.wall {
            Wall::North | Wall::South => size_m.x,
            Wall::East | Wall::West => size_m.z,
        };
        let (u0, u1) = (o.offset_m - o.width_m / 2.0, o.offset_m + o.width_m / 2.0);
        if u0 < -length / 2.0 || u1 > length / 2.0 {
            return Err(outside("opening is wider than the wall allows"));
        }
        if sill + o.height_m > size_m.y {
            return Err(outside("opening reaches above the wall"));
        }
        resolved.push((
            o.wall,
            Rect {
                u0,
                u1,
                v0: sill,
                v1: sill + o.height_m,
            },
        ));
    }
    for (b, (wall_b, rb)) in resolved.iter().enumerate() {
        for (a, (wall_a, ra)) in resolved.iter().enumerate().take(b) {
            if wall_a == wall_b
                && ra.u1.min(rb.u1) > ra.u0.max(rb.u0)
                && ra.v1.min(rb.v1) > ra.v0.max(rb.v0)
            {
                return Err(GeneratorError::OverlappingOpenings { a, b });
            }
        }
    }

    let (hx, hz) = (size_m.x / 2.0, size_m.z / 2.0);
    let slab = |y0: f32, color: LinearRgb| {
        merge(
            &[Piece {
                size: Vec3::new(size_m.x + 2.0 * t, t, size_m.z + 2.0 * t),
                centre_xz: [0.0, 0.0],
                y0,
            }],
            color,
        )
    };
    let mut parts = vec![("floor".to_owned(), slab(-t, options.floor_color)?)];
    let walls = [
        (Wall::North, "wall_north", -(hx + t), hx + t),
        (Wall::South, "wall_south", -(hx + t), hx + t),
        (Wall::East, "wall_east", -hz, hz),
        (Wall::West, "wall_west", -hz, hz),
    ];
    for (wall, name, lo, hi) in walls {
        let rects: Vec<Rect> = resolved
            .iter()
            .filter(|(w, _)| *w == wall)
            .map(|(_, r)| *r)
            .collect();
        let pieces = wall_pieces(wall, lo, hi, size_m.y, t, size_m, &rects);
        parts.push((name.to_owned(), merge(&pieces, options.wall_color)?));
    }
    if options.ceiling {
        parts.push(("ceiling".to_owned(), slab(size_m.y, options.ceiling_color)?));
    }
    Ok(parts)
}

/// The role of a [`room`] part by its name: `wall_north|south|east|west` → `Wall(..)`,
/// `ceiling` → `Ceiling`, anything else (`floor`, …) → `Object`.
pub fn room_part_role(part: &str) -> NodeRole {
    match part {
        "wall_north" => NodeRole::Wall(Wall::North),
        "wall_south" => NodeRole::Wall(Wall::South),
        "wall_east" => NodeRole::Wall(Wall::East),
        "wall_west" => NodeRole::Wall(Wall::West),
        "ceiling" => NodeRole::Ceiling,
        _ => NodeRole::Object,
    }
}

/// Builds a ground plane of `size_m[0]` × `size_m[1]` metres (x × z) at `y = 0`, centred
/// on the origin.
///
/// # Errors
/// [`GeneratorError::InvalidSize`] if a size component is not finite or not positive.
pub fn ground(size_m: [f32; 2], color: LinearRgb) -> Result<Mesh, GeneratorError> {
    if !positive(size_m[0]) || !positive(size_m[1]) {
        return Err(GeneratorError::InvalidSize {
            reason: "ground size components must be finite and greater than 0",
        });
    }
    primitive_mesh(
        Primitive::Plane,
        Vec3::new(size_m[0], 0.0, size_m[1]),
        color,
    )
    .map_err(|_| GeneratorError::InvalidSize {
        reason: "ground size is not valid for a plane",
    })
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
