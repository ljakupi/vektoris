//! The scene graph: meshes, a node hierarchy, a camera, lights and a background colour.

use crate::lights::Lights;
use vektoris_camera::Camera;
use vektoris_core::color::Srgb8;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Mat4;
use vektoris_core::mesh::Mesh;
use vektoris_core::transform::Transform;

/// Identifies a node within one [`Scene`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

/// Identifies a mesh within one [`Scene`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshId(u32);

/// A node of the scene hierarchy.
#[derive(Debug, Clone)]
pub struct Node {
    /// Node name (not necessarily unique).
    pub name: String,
    /// Parent node, or `None` for a root node.
    pub parent: Option<NodeId>,
    /// Transform relative to the parent (or to the world for a root node).
    pub local: Transform,
    /// Mesh drawn at this node, if any.
    pub mesh: Option<MeshId>,
    /// Whether this node and its subtree are drawn.
    pub visible: bool,
}

/// One mesh instance to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawItem {
    /// The node that places the mesh.
    pub node: NodeId,
    /// The mesh to draw.
    pub mesh: MeshId,
    /// The node's world matrix.
    pub world: Mat4,
}

/// Errors from building a scene.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SceneError {
    /// The parent node does not exist in this scene.
    #[error("unknown parent node {parent:?}")]
    UnknownParent {
        /// The rejected parent ID.
        parent: NodeId,
    },
    /// The mesh does not exist in this scene.
    #[error("unknown mesh {mesh:?}")]
    UnknownMesh {
        /// The rejected mesh ID.
        mesh: MeshId,
    },
}

/// A scene: meshes placed by a node hierarchy, a camera, lights and a background colour.
#[derive(Debug, Clone)]
pub struct Scene {
    meshes: Vec<Mesh>,
    nodes: Vec<Node>,
    /// The camera.
    pub camera: Camera,
    /// The lights.
    pub lights: Lights,
    /// Background colour.
    pub background: Srgb8,
}

impl Scene {
    /// An empty scene with the given camera, default lights and background `#9aa4ad`.
    pub fn new(camera: Camera) -> Self {
        let _ = camera;
        todo!()
    }

    /// Adds a mesh and returns its ID.
    pub fn add_mesh(&mut self, mesh: Mesh) -> MeshId {
        let _ = mesh;
        todo!()
    }

    /// Adds a visible node and returns its ID.
    ///
    /// # Errors
    /// [`SceneError::UnknownParent`] or [`SceneError::UnknownMesh`] if `parent` or `mesh`
    /// is not part of this scene.
    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        parent: Option<NodeId>,
        local: Transform,
        mesh: Option<MeshId>,
    ) -> Result<NodeId, SceneError> {
        let _ = (name.into(), parent, local, mesh);
        todo!()
    }

    /// The node with the given ID.
    pub fn node(&self, id: NodeId) -> &Node {
        let _ = (id, &self.nodes);
        todo!()
    }

    /// The node with the given ID, mutably.
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        let _ = id;
        todo!()
    }

    /// The mesh with the given ID.
    pub fn mesh(&self, id: MeshId) -> &Mesh {
        let _ = (id, &self.meshes);
        todo!()
    }

    /// The first node (in insertion order) with the given name.
    pub fn find_node(&self, name: &str) -> Option<NodeId> {
        let _ = name;
        todo!()
    }

    /// World matrix of a node: the product of the local matrices along its parent chain.
    pub fn world_matrix(&self, id: NodeId) -> Mat4 {
        let _ = id;
        todo!()
    }

    /// Visible nodes that have a mesh, in insertion order; an invisible node hides its subtree.
    pub fn draw_list(&self) -> Vec<DrawItem> {
        todo!()
    }

    /// Union of mesh bounds transformed by world matrices over the draw list; None if empty.
    pub fn bounds(&self) -> Option<Aabb> {
        todo!()
    }
}

#[cfg(test)]
mod tests;
