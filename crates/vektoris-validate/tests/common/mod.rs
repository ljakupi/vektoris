//! `TestScene`: hand-made scenes for validator tests (#25), shared by the validator
//! issues #26–#31. Placement mirrors `vektoris_scene::build_scene`: a group node
//! `"{id}"` at T(ground point) · R(yaw), with children `"{id}/{part}"` holding the meshes.
//!
//! Include it with `mod common;`. A test file that does not use every helper adds
//! `#[expect(dead_code, reason = "...")]` on that `mod` item.

use vektoris_camera::{Camera, Lens};
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::rotation;
use vektoris_core::transform::Transform;
use vektoris_scene::{NodeId, Primitive, RoomOptions, Scene, ground, primitive_mesh, room};
use vektoris_validate::{ObjectKind, SceneObject, TimeRange, ValidationInput};

/// Clay grey used for every test mesh (colour does not matter to validators).
const GREY: LinearRgb = LinearRgb {
    r: 0.5,
    g: 0.5,
    b: 0.5,
};

/// A scene under construction plus the shot objects placed in it.
pub struct TestScene {
    scene: Scene,
    objects: Vec<SceneObject>,
}

impl TestScene {
    /// An empty scene whose camera stands at `camera_position` and looks at `look_at`
    /// with the default lens.
    pub fn new(camera_position: [f32; 3], look_at: [f32; 3]) -> Self {
        let camera = Camera::look_at(
            Vec3::from_array(camera_position),
            Vec3::from_array(look_at),
            Lens::default(),
        )
        .expect("test camera position differs from its target");
        Self {
            scene: Scene::new(camera),
            objects: Vec::new(),
        }
    }

    /// Adds a box object of `size_m` with its ground point at `ground_point_m`, turned
    /// by `yaw_deg`: group `"{id}"` and child `"{id}/mesh"`. Returns the group node.
    pub fn add_box(
        &mut self,
        id: &str,
        kind: ObjectKind,
        size_m: [f32; 3],
        ground_point_m: [f32; 3],
        yaw_deg: f32,
    ) -> NodeId {
        let mesh = primitive_mesh(Primitive::Box, Vec3::from_array(size_m), GREY)
            .expect("valid test box size");
        let root = Transform::new(
            Vec3::from_array(ground_point_m),
            rotation::yaw_deg(yaw_deg),
            Vec3::ONE,
        );
        self.add_object(id, kind, root, vec![("mesh".to_owned(), mesh)])
    }

    /// Adds a room of interior `size_m` (default options) whose floor centre is at
    /// `position_m`: group `"{id}"`, children `"{id}/floor"`, `"{id}/wall_*"`.
    pub fn add_room(&mut self, id: &str, size_m: [f32; 3], position_m: [f32; 3]) -> NodeId {
        let parts = room(Vec3::from_array(size_m), &[], &RoomOptions::default())
            .expect("valid test room size");
        let root = Transform::new(Vec3::from_array(position_m), Quat::IDENTITY, Vec3::ONE);
        self.add_object(id, ObjectKind::Room, root, parts)
    }

    /// Adds a ground plane of `size_xz_m` centred on the origin at `y = 0`: group
    /// `"{id}"`, child `"{id}/mesh"`.
    pub fn add_ground(&mut self, id: &str, size_xz_m: [f32; 2]) -> NodeId {
        let mesh = ground(size_xz_m, GREY).expect("valid test ground size");
        self.add_object(
            id,
            ObjectKind::Ground,
            Transform::IDENTITY,
            vec![("mesh".to_owned(), mesh)],
        )
    }

    /// The scene, for edits the builder does not cover (hiding nodes, extra parents).
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    /// Validation input: output 1280×720 px, time range `[0, 2)` s, objects in the
    /// order they were added (scale 1, no catalog info).
    pub fn input(&self, required: &[&str]) -> ValidationInput<'_> {
        ValidationInput {
            scene: &self.scene,
            objects: self.objects.clone(),
            required_in_frame: required.iter().map(|s| (*s).to_owned()).collect(),
            output_px: [1280, 720],
            time_range: TimeRange {
                from_s: 0.0,
                to_s: 2.0,
            },
        }
    }

    fn add_object(
        &mut self,
        id: &str,
        kind: ObjectKind,
        root: Transform,
        parts: Vec<(String, vektoris_core::mesh::Mesh)>,
    ) -> NodeId {
        let group = self
            .scene
            .add_node(id, None, root, None)
            .expect("group node without parent");
        for (part, mesh) in parts {
            let mesh = self.scene.add_mesh(mesh);
            self.scene
                .add_node(
                    format!("{id}/{part}"),
                    Some(group),
                    Transform::IDENTITY,
                    Some(mesh),
                )
                .expect("part node under its group");
        }
        self.objects.push(SceneObject {
            id: id.to_owned(),
            node: group,
            kind,
            scale: 1.0,
            catalog: None,
        });
        group
    }
}
