//! Set and cast entries with their placement.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::asset_ref::AssetRef;

/// A static scene element. Exactly one of `asset`, `primitive` or `generator` is the
/// source (checked by semantic validation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetEntry {
    /// Object ID, snake_case, unique in the shot. Required.
    pub id: String,
    /// Asset source: `catalog:<category>/<name>` or `file:<path>` (relative to the shot file). Optional; exactly one source.
    pub asset: Option<AssetRef>,
    /// Primitive source (box, plane, cylinder, ...). Optional; exactly one source.
    pub primitive: Option<PrimitiveKind>,
    /// Generator source (room, ground). Optional; exactly one source.
    pub generator: Option<GeneratorKind>,
    /// Size in metres `[x, y, z]` for primitives and generators. Required for primitives and generators.
    pub size_m: Option<[f32; 3]>,
    /// Door and window openings; rooms only. Default empty.
    #[serde(default)]
    pub openings: Vec<Opening>,
    /// Colour `"#rrggbb"` (sRGB); primitives and generators only. Optional.
    pub color: Option<String>,
    /// Ground point position in metres `[x, y, z]`. Default `[0, 0, 0]`.
    #[serde(default)]
    pub position_m: [f32; 3],
    /// Rotation about +Y in degrees, counter-clockwise seen from above. Optional, default 0.
    pub yaw_deg: Option<f32>,
    /// Rotation in degrees, intrinsic XYZ `[x, y, z]`. Optional, default [0, 0, 0].
    pub rotation_deg: Option<[f32; 3]>,
    /// Uniform scale factor. Default 1.
    #[serde(default = "default_scale")]
    pub scale: f32,
}

/// A character or other actor placed in the shot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CastEntry {
    /// Object ID, snake_case, unique in the shot. Required.
    pub id: String,
    /// Asset: `catalog:<category>/<name>` or `file:<path>` (relative to the shot file). Required.
    pub asset: AssetRef,
    /// Ground point position in metres `[x, y, z]`. Default `[0, 0, 0]`.
    #[serde(default)]
    pub position_m: [f32; 3],
    /// Rotation about +Y in degrees, counter-clockwise seen from above. Optional, default 0.
    pub yaw_deg: Option<f32>,
    /// Rotation in degrees, intrinsic XYZ `[x, y, z]`. Optional, default [0, 0, 0].
    pub rotation_deg: Option<[f32; 3]>,
    /// Uniform scale factor. Default 1.
    #[serde(default = "default_scale")]
    pub scale: f32,
}

/// Built-in primitive shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    /// Axis-aligned box.
    Box,
    /// Flat plane.
    Plane,
    /// Upright cylinder.
    Cylinder,
    /// Sphere.
    Sphere,
    /// Upright capsule.
    Capsule,
    /// Wedge (ramp).
    Wedge,
    /// Straight stairs.
    Stairs,
}

/// Built-in procedural generators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorKind {
    /// Room with floor, walls and optional openings.
    Room,
    /// Ground plane.
    Ground,
}

/// A door or window opening in a room wall.
///
/// Walls: north = −Z, south = +Z, east = +X, west = −X (seen from inside the room).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// Wall that holds the opening. Required.
    pub wall: Wall,
    /// Door or window. Required.
    pub kind: OpeningKind,
    /// Offset of the opening centre from the wall centre, in metres. Default 0.
    #[serde(default)]
    pub offset_m: f32,
    /// Opening width in metres. Required.
    pub width_m: f32,
    /// Opening height in metres. Required.
    pub height_m: f32,
    /// Height of the bottom edge above the floor in metres. Default: door 0.0, window 0.9.
    pub sill_m: Option<f32>,
}

/// Room wall: north = −Z, south = +Z, east = +X, west = −X.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Wall {
    /// Wall on the −Z side.
    North,
    /// Wall on the +Z side.
    South,
    /// Wall on the +X side.
    East,
    /// Wall on the −X side.
    West,
}

/// Kind of wall opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    /// Door (default sill 0.0 m).
    Door,
    /// Window (default sill 0.9 m).
    Window,
}

fn default_scale() -> f32 {
    1.0
}
