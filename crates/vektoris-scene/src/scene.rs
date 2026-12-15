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
        Self {
            meshes: Vec::new(),
            nodes: Vec::new(),
            camera,
            lights: Lights::default(),
            background: Srgb8 {
                r: 0x9a,
                g: 0xa4,
                b: 0xad,
            },
        }
    }

    /// Adds a mesh and returns its ID.
    ///
    /// # Panics
    /// If the scene already holds `u32::MAX` meshes.
    pub fn add_mesh(&mut self, mesh: Mesh) -> MeshId {
        let id = MeshId(u32::try_from(self.meshes.len()).expect("mesh count fits in u32"));
        self.meshes.push(mesh);
        id
    }

    /// Adds a visible node and returns its ID.
    ///
    /// # Errors
    /// [`SceneError::UnknownParent`] or [`SceneError::UnknownMesh`] if `parent` or `mesh`
    /// is not part of this scene.
    ///
    /// # Panics
    /// If the scene already holds `u32::MAX` nodes.
    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        parent: Option<NodeId>,
        local: Transform,
        mesh: Option<MeshId>,
    ) -> Result<NodeId, SceneError> {
        if let Some(parent) = parent
            && parent.0 as usize >= self.nodes.len()
        {
            return Err(SceneError::UnknownParent { parent });
        }
        if let Some(mesh) = mesh
            && mesh.0 as usize >= self.meshes.len()
        {
            return Err(SceneError::UnknownMesh { mesh });
        }
        let id = NodeId(u32::try_from(self.nodes.len()).expect("node count fits in u32"));
        self.nodes.push(Node {
            name: name.into(),
            parent,
            local,
            mesh,
            visible: true,
        });
        Ok(id)
    }

    /// The node with the given ID.
    ///
    /// # Panics
    /// If `id` does not belong to this scene.
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    /// The node with the given ID, mutably.
    ///
    /// # Panics
    /// If `id` does not belong to this scene.
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0 as usize]
    }

    /// The mesh with the given ID.
    ///
    /// # Panics
    /// If `id` does not belong to this scene.
    pub fn mesh(&self, id: MeshId) -> &Mesh {
        &self.meshes[id.0 as usize]
    }

    /// The first node (in insertion order) with the given name.
    pub fn find_node(&self, name: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .position(|n| n.name == name)
            .and_then(|i| u32::try_from(i).ok())
            .map(NodeId)
    }

    /// World matrix of a node: the product of the local matrices along its parent chain.
    ///
    /// # Panics
    /// If `id` does not belong to this scene.
    pub fn world_matrix(&self, id: NodeId) -> Mat4 {
        let mut world = Mat4::IDENTITY;
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.node(id);
            world = node.local.to_mat4() * world;
            current = node.parent;
        }
        world
    }

    /// Visible nodes that have a mesh, in insertion order; an invisible node hides its subtree.
    pub fn draw_list(&self) -> Vec<DrawItem> {
        // Parents are always inserted before their children, so one pass suffices.
        let mut shown = Vec::with_capacity(self.nodes.len());
        let mut items = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            let parent_shown = node.parent.is_none_or(|p| shown[p.0 as usize]);
            let is_shown = node.visible && parent_shown;
            shown.push(is_shown);
            if let (true, Some(mesh)) = (is_shown, node.mesh) {
                let id = NodeId(u32::try_from(i).expect("node count fits in u32"));
                items.push(DrawItem {
                    node: id,
                    mesh,
                    world: self.world_matrix(id),
                });
            }
        }
        items
    }

    /// Union of mesh bounds transformed by world matrices over the draw list; None if empty.
    pub fn bounds(&self) -> Option<Aabb> {
        self.draw_list()
            .iter()
            .map(|item| self.mesh(item.mesh).bounds().transformed(&item.world))
            .reduce(|a, b| a.union(&b))
    }
}

#[cfg(test)]
mod tests;
