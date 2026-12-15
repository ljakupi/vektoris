//! The scene graph: meshes, a node hierarchy, a camera, lights and a background colour.

use crate::generators::Wall;
use crate::lights::Lights;
use vektoris_camera::Camera;
use vektoris_core::color::Srgb8;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat3, Mat4, Vec3};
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
    /// Role for view-dependent drawing. [`NodeRole::Object`] unless set.
    pub role: NodeRole,
}

/// Smallest `dot(outward normal, direction to the viewer)` at which an orthographic view
/// cuts a wall or ceiling away (≈ 88.9°: edge-on walls stay).
pub const CUTAWAY_MIN_DOT: f32 = 0.02;

/// What a node is, for view-dependent drawing such as the orthographic cutaway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeRole {
    /// Any other node. Always drawn.
    #[default]
    Object,
    /// A room wall (generator part `wall_*`).
    Wall(Wall),
    /// A room ceiling (generator part `ceiling`).
    Ceiling,
}

impl NodeRole {
    /// Outward normal in the node's local (room-local) space: North −Z, South +Z,
    /// East +X, West −X, Ceiling +Y; `None` for `Object`.
    pub fn outward_normal(self) -> Option<Vec3> {
        match self {
            Self::Object => None,
            Self::Wall(Wall::North) => Some(Vec3::NEG_Z),
            Self::Wall(Wall::South) => Some(Vec3::Z),
            Self::Wall(Wall::East) => Some(Vec3::X),
            Self::Wall(Wall::West) => Some(Vec3::NEG_X),
            Self::Ceiling => Some(Vec3::Y),
        }
    }

    /// Whether an orthographic view looking along `forward` (world space) cuts this node
    /// away: its outward normal, transformed by the inverse-transpose of `world`'s upper
    /// 3×3 and normalised, has `dot(n, -forward.normalize()) > CUTAWAY_MIN_DOT`.
    /// `false` for `Object`, for a degenerate (zero) transformed normal and for a
    /// zero or non-finite `forward`. A mirrored `world` (negative determinant) is
    /// handled: the cofactor matrix is `det · M⁻ᵀ`, so its sign is undone.
    pub fn is_cut_away(self, world: &Mat4, forward: Vec3) -> bool {
        let Some(local) = self.outward_normal() else {
            return false;
        };
        let forward = forward.normalize_or_zero();
        if forward == Vec3::ZERO || !forward.is_finite() {
            return false;
        }
        let c0 = world.x_axis.truncate();
        let c1 = world.y_axis.truncate();
        let c2 = world.z_axis.truncate();
        // Cofactor matrix columns; it equals det * inverse-transpose.
        let cofactor = Mat3::from_cols(c1.cross(c2), c2.cross(c0), c0.cross(c1));
        let det = c0.dot(c1.cross(c2));
        let sign = if det < 0.0 { -1.0 } else { 1.0 };
        let normal = (cofactor * local * sign).normalize_or_zero();
        if normal == Vec3::ZERO || !normal.is_finite() {
            return false;
        }
        normal.dot(-forward) > CUTAWAY_MIN_DOT
    }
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
            role: NodeRole::Object,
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
