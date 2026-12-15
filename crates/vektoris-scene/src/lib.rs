//! Scene graph, transforms, primitives and generators; builds a scene from a shot and evaluates it at a time.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod build;
mod build_camera;
mod build_lights;
pub mod generators;
pub mod lights;
mod model;
pub mod primitives;
pub mod scene;

pub use build::{BuildError, BuiltScene, MissingAsset, build_scene};
pub use build_camera::camera_from_spec;
pub use build_lights::lights_from_spec;
pub use generators::{
    GeneratorError, Opening, OpeningKind, RoomOptions, Wall, ground, room, room_part_role,
};
pub use lights::{DirectionalLight, Lights};
pub use primitives::{Primitive, PrimitiveError, primitive_mesh};
pub use scene::{CUTAWAY_MIN_DOT, DrawItem, MeshId, Node, NodeId, NodeRole, Scene, SceneError};
