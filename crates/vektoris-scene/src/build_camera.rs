//! The shot camera: lens and orientation from a [`CameraSpec`].

use std::collections::BTreeMap;

use vektoris_camera::Camera;
use vektoris_schema::CameraSpec;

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
    let _ = (spec, objects, scene);
    todo!("#22: camera from the shot's camera spec")
}
