//! The shot camera: lens and orientation from a [`CameraSpec`].

use std::collections::BTreeMap;

use vektoris_camera::{Camera, Lens};
use vektoris_core::glam::Vec3;
use vektoris_schema::{CameraSpec, LookAt};

use crate::build::BuildError;
use crate::scene::{NodeId, Scene};

/// Builds the camera of a shot: the lens from the spec (checked with
/// `Lens::validate`), positioned at `position_m` and looking at the `look_at` point, or
/// for an object ID at the centre of that object's world bounds (its ground point if
/// nothing of it is drawn). `aperture_f` and `focus_distance_m` are not used.
///
/// `objects` maps shot object IDs to their group nodes in `scene`
/// (see [`crate::BuiltScene::objects`]).
///
/// # Errors
/// [`BuildError::Camera`] for an invalid lens or a camera positioned at its target
/// ([`vektoris_camera::CameraError::DegenerateLookAt`]).
pub fn camera_from_spec(
    spec: &CameraSpec,
    objects: &BTreeMap<String, NodeId>,
    scene: &Scene,
) -> Result<Camera, BuildError> {
    let lens = Lens {
        focal_length_mm: spec.focal_length_mm,
        sensor_mm: spec.sensor_mm,
        near_m: spec.near_m,
        far_m: spec.far_m,
    };
    lens.validate()?;
    let target = match &spec.look_at {
        LookAt::Point(point) => Vec3::from_array(*point),
        LookAt::Object(id) => object_center(id, objects, scene),
    };
    Ok(Camera::look_at(
        Vec3::from_array(spec.position_m),
        target,
        lens,
    )?)
}

/// The centre of the world bounds of the drawn meshes below the object's group node, or
/// the group node's world position when none is drawn.
fn object_center(id: &str, objects: &BTreeMap<String, NodeId>, scene: &Scene) -> Vec3 {
    // A validated shot only references existing objects; fall back to the origin otherwise.
    let Some(&group) = objects.get(id) else {
        return Vec3::ZERO;
    };
    scene
        .draw_list()
        .iter()
        .filter(|item| is_within(scene, item.node, group))
        .map(|item| scene.mesh(item.mesh).bounds().transformed(&item.world))
        .reduce(|a, b| a.union(&b))
        .map_or_else(
            || scene.world_matrix(group).transform_point3(Vec3::ZERO),
            |bounds| bounds.center(),
        )
}

/// Whether `node` is `group` or one of its descendants.
fn is_within(scene: &Scene, node: NodeId, group: NodeId) -> bool {
    let mut current = Some(node);
    while let Some(id) = current {
        if id == group {
            return true;
        }
        current = scene.node(id).parent;
    }
    false
}
