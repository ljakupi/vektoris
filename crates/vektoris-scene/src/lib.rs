//! Scene graph, transforms, primitives and generators; builds a scene from a shot and evaluates it at a time.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod build;
pub mod generators;
pub mod lights;
mod model;
pub mod primitives;
pub mod scene;

pub use build::{BuildError, BuiltScene, MissingAsset, build_scene};
pub use generators::{GeneratorError, Opening, OpeningKind, RoomOptions, Wall, ground, room};
pub use lights::{DirectionalLight, Lights};
pub use primitives::{Primitive, PrimitiveError, primitive_mesh};
pub use scene::{DrawItem, MeshId, Node, NodeId, Scene, SceneError};
