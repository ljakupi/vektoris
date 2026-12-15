//! Instantiating imported glTF models in a [`Scene`].

use crate::scene::{MeshId, NodeId, Scene, SceneError};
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
        // The group node comes first so an unknown parent fails before anything is added.
        let group = self.add_node(name, parent, root, None)?;
        let mesh_ids: Vec<MeshId> = model
            .meshes
            .iter()
            .map(|mesh| self.add_mesh(mesh.clone()))
            .collect();

        // Model nodes, parents before children, in depth-first pre-order from the roots.
        let mut scene_ids: Vec<Option<NodeId>> = vec![None; model.nodes.len()];
        let mut full_names: Vec<(usize, String)> = Vec::new();
        let mut stack: Vec<(usize, NodeId)> =
            model.roots.iter().rev().map(|&r| (r, group)).collect();
        while let Some((index, scene_parent)) = stack.pop() {
            let Some(node) = model.nodes.get(index) else {
                continue;
            };
            if scene_ids[index].is_some() {
                continue;
            }
            let full_name = match &node.name {
                Some(n) => format!("{name}/{n}"),
                None => format!("{name}/node_{index}"),
            };
            let mesh = node.meshes.first().and_then(|&m| mesh_ids.get(m)).copied();
            let id = self.add_node(full_name.clone(), Some(scene_parent), node.local, mesh)?;
            scene_ids[index] = Some(id);
            full_names.push((index, full_name));
            stack.extend(node.children.iter().rev().map(|&c| (c, id)));
        }

        // One extra child per additional mesh of a node.
        for (index, full_name) in full_names {
            let (Some(node), Some(id)) = (model.nodes.get(index), scene_ids[index]) else {
                continue;
            };
            for (k, &mesh_index) in node.meshes.iter().enumerate().skip(1) {
                let mesh = mesh_ids.get(mesh_index).copied();
                self.add_node(
                    format!("{full_name}#{k}"),
                    Some(id),
                    Transform::IDENTITY,
                    mesh,
                )?;
            }
        }
        Ok(group)
    }
}
