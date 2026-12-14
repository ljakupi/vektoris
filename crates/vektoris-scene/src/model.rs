//! Instantiating imported glTF models in a [`Scene`].

use crate::scene::{NodeId, Scene, SceneError};
use vektoris_assets::gltf_import::ImportedModel;
use vektoris_core::transform::Transform;

impl Scene {
    /// Adds an imported model under a new group node and returns the group node.
    ///
    /// The model's meshes are added once and shared by all nodes that reference them.
    /// The group node is named `name`, has the local transform `root` and the given
    /// `parent`. Model nodes are recreated below it and named `"{name}/{gltf node name}"`,
    /// or `"{name}/node_{index}"` when unnamed. A glTF node with several meshes draws its
    /// first mesh itself and gets one child node (identity transform) per extra mesh,
    /// named `"{node name}#{k}"` where `k` is the mesh's position in the node's mesh list.
    ///
    /// # Errors
    /// [`SceneError::UnknownParent`] if `parent` is not part of this scene.
    pub fn add_model(
        &mut self,
        model: &ImportedModel,
        name: &str,
        parent: Option<NodeId>,
        root: Transform,
    ) -> Result<NodeId, SceneError> {
        let _ = (model, name, parent, root);
        todo!("issue #9: instantiate the model's meshes and node hierarchy")
    }
}
