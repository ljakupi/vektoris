//! The collision world: world-space geometry of every shot object, with ray, inside and
//! distance queries.

use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_scene::Scene;

use crate::context::{ObjectKind, SceneObject};

/// World-space geometry of all objects, sorted by ID.
#[derive(Debug)]
pub struct CollisionWorld {
    objects: Vec<ObjectGeometry>,
}

/// The geometry of one shot object.
#[derive(Debug)]
pub struct ObjectGeometry {
    /// Shot object ID.
    pub id: String,
    /// Kind of shot entry.
    pub kind: ObjectKind,
    /// Union of the part bounds; `None` without parts.
    pub bounds: Option<Aabb>,
    /// The object's visible meshes.
    pub parts: Vec<Part>,
}

/// One visible mesh of an object, in world space.
#[derive(Debug)]
pub struct Part {
    name: String,
    bounds: Aabb,
    vertices: Vec<Vec3>,
}

impl Part {
    /// Node name, e.g. `"table/mesh"` or `"room/wall_north"`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// World-space bounds.
    pub fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// World-space vertices, as transformed (before merging duplicates).
    pub fn vertices(&self) -> &[Vec3] {
        &self.vertices
    }

    /// Whether the part has a collision shape (finite vertices, buildable mesh).
    pub fn has_shape(&self) -> bool {
        todo!("#25: Part::has_shape")
    }

    /// Whether the part is closed: watertight and consistently oriented. `false`
    /// without a shape.
    pub fn is_closed(&self) -> bool {
        todo!("#25: Part::is_closed")
    }
}

/// A surface hit.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// ID of the hit object.
    pub object_id: String,
    /// Name of the hit part.
    pub part: String,
    /// Distance from the query origin in metres.
    pub distance_m: f32,
}

impl CollisionWorld {
    /// Builds the geometry of `objects` from the visible draw items of `scene`.
    pub fn new(scene: &Scene, objects: &[SceneObject]) -> Self {
        let _ = (scene, objects);
        todo!("#25: CollisionWorld::new")
    }

    /// All objects, sorted by ID.
    pub fn objects(&self) -> &[ObjectGeometry] {
        &self.objects
    }

    /// The object with ID `id`.
    pub fn object(&self, id: &str) -> Option<&ObjectGeometry> {
        let _ = id;
        todo!("#25: CollisionWorld::object")
    }

    /// Nearest surface hit along `direction` (normalised internally; zero → `None`)
    /// within `max_m`, over the objects accepted by `filter`.
    pub fn cast_ray(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_m: f32,
        filter: &dyn Fn(&ObjectGeometry) -> bool,
    ) -> Option<Hit> {
        let _ = (origin, direction, max_m, filter);
        todo!("#25: CollisionWorld::cast_ray")
    }

    /// `(object id, part name)` of every closed part whose surface contains `point`,
    /// sorted.
    pub fn parts_containing(
        &self,
        point: Vec3,
        filter: &dyn Fn(&ObjectGeometry) -> bool,
    ) -> Vec<(String, String)> {
        let _ = (point, filter);
        todo!("#25: CollisionWorld::parts_containing")
    }

    /// Nearest surface to `point` (unsigned distance).
    pub fn nearest_surface(
        &self,
        point: Vec3,
        filter: &dyn Fn(&ObjectGeometry) -> bool,
    ) -> Option<Hit> {
        let _ = (point, filter);
        todo!("#25: CollisionWorld::nearest_surface")
    }
}
