//! The collision world: world-space geometry of every shot object, with ray, inside and
//! distance queries.

use std::collections::BTreeMap;

use parry3d::math::Pose;
use parry3d::query::{PointQuery, Ray, RayCast};
use parry3d::shape::{TriMesh, TriMeshFlags};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat3, Vec3};
use vektoris_scene::{NodeId, Scene};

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
    shape: Option<TriMesh>,
    closed: bool,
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
        self.shape.is_some()
    }

    /// Whether the part is closed: watertight and consistently oriented. `false`
    /// without a shape.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The triangles of the collision shape (duplicate vertices merged), wound
    /// counter-clockwise seen from outside; empty without a shape.
    pub(crate) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.shape.iter().flat_map(|shape| {
            let vertices = shape.vertices();
            shape
                .indices()
                .iter()
                .map(|&[a, b, c]| [a, b, c].map(|i| vertices[i as usize]))
        })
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

/// Bit pattern of a position with `-0.0` folded into `0.0`, for exact merging.
fn position_key(p: Vec3) -> [u32; 3] {
    let bits = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
    [bits(p.x), bits(p.y), bits(p.z)]
}

/// Merges bit-identical positions and checks that every directed edge `a->b` is used as
/// often as `b->a`.
fn is_closed_mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> bool {
    let mut ids: BTreeMap<[u32; 3], usize> = BTreeMap::new();
    let merged: Vec<usize> = vertices
        .iter()
        .map(|&v| {
            let next = ids.len();
            *ids.entry(position_key(v)).or_insert(next)
        })
        .collect();
    let mut edges: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for tri in triangles {
        let [a, b, c] = tri.map(|i| merged[i as usize]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from == to {
                continue;
            }
            *edges.entry((from, to)).or_insert(0) += 1;
        }
    }
    edges
        .iter()
        .all(|(&(from, to), &n)| edges.get(&(to, from)).copied().unwrap_or(0) == n)
}

fn build_part(scene: &Scene, item: &vektoris_scene::DrawItem) -> Part {
    let mesh = scene.mesh(item.mesh);
    let vertices: Vec<Vec3> = mesh
        .positions()
        .iter()
        .map(|&p| item.world.transform_point3(p))
        .collect();
    // `Mesh` construction rejects meshes without vertices, so there is always a point.
    let bounds =
        Aabb::from_points(vertices.iter().copied()).expect("a Mesh always has at least one vertex");
    let name = scene.node(item.node).name.clone();
    let mut part = Part {
        name,
        bounds,
        vertices,
        shape: None,
        closed: false,
    };
    if part.vertices.iter().any(|v| !v.is_finite()) {
        return part;
    }
    let mirrored = Mat3::from_mat4(item.world).determinant() < 0.0;
    let triangles: Vec<[u32; 3]> = mesh
        .indices()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[a, b, c]| if mirrored { [a, c, b] } else { [a, b, c] })
        .collect();
    let closed = is_closed_mesh(&part.vertices, &triangles);
    if let Ok(shape) = TriMesh::with_flags(
        part.vertices.clone(),
        triangles,
        TriMeshFlags::ORIENTED | TriMeshFlags::MERGE_DUPLICATE_VERTICES,
    ) {
        part.shape = Some(shape);
        part.closed = closed;
    }
    part
}

impl CollisionWorld {
    /// Builds the geometry of `objects` from the visible draw items of `scene`.
    pub fn new(scene: &Scene, objects: &[SceneObject]) -> Self {
        let mut sorted: Vec<&SceneObject> = objects.iter().collect();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        let owner: BTreeMap<NodeId, usize> = sorted
            .iter()
            .enumerate()
            .map(|(i, o)| (o.node, i))
            .collect();
        let mut geometry: Vec<ObjectGeometry> = sorted
            .iter()
            .map(|o| ObjectGeometry {
                id: o.id.clone(),
                kind: o.kind,
                bounds: None,
                parts: Vec::new(),
            })
            .collect();
        for item in scene.draw_list() {
            let mut current = Some(item.node);
            let mut found = None;
            while let Some(id) = current {
                if let Some(&i) = owner.get(&id) {
                    found = Some(i);
                    break;
                }
                current = scene.node(id).parent;
            }
            if let Some(i) = found {
                geometry[i].parts.push(build_part(scene, &item));
            }
        }
        for object in &mut geometry {
            object.bounds = object
                .parts
                .iter()
                .map(Part::bounds)
                .reduce(|a, b| a.union(&b));
        }
        Self { objects: geometry }
    }

    /// All objects, sorted by ID.
    pub fn objects(&self) -> &[ObjectGeometry] {
        &self.objects
    }

    /// The object with ID `id`.
    pub fn object(&self, id: &str) -> Option<&ObjectGeometry> {
        self.objects
            .binary_search_by(|o| o.id.as_str().cmp(id))
            .ok()
            .map(|i| &self.objects[i])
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
        let dir = direction.try_normalize()?;
        if !origin.is_finite() || max_m.is_nan() {
            return None;
        }
        let ray = Ray::new(origin, dir);
        let mut best: Option<Hit> = None;
        for object in self.objects.iter().filter(|o| filter(o)) {
            for part in &object.parts {
                let Some(shape) = &part.shape else { continue };
                let Some(t) = shape.cast_ray(&Pose::IDENTITY, &ray, max_m, false) else {
                    continue;
                };
                if best.as_ref().is_none_or(|b| t < b.distance_m) {
                    best = Some(Hit {
                        object_id: object.id.clone(),
                        part: part.name.clone(),
                        distance_m: t,
                    });
                }
            }
        }
        best
    }

    /// `(object id, part name)` of every closed part whose surface contains `point`,
    /// sorted.
    pub fn parts_containing(
        &self,
        point: Vec3,
        filter: &dyn Fn(&ObjectGeometry) -> bool,
    ) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for object in self.objects.iter().filter(|o| filter(o)) {
            for part in &object.parts {
                let (b, Some(shape)) = (part.bounds, &part.shape) else {
                    continue;
                };
                if part.closed
                    && point.cmpge(b.min).all()
                    && point.cmple(b.max).all()
                    && shape.contains_point(&Pose::IDENTITY, point)
                {
                    found.push((object.id.clone(), part.name.clone()));
                }
            }
        }
        found.sort();
        found
    }

    /// Nearest surface to `point` (unsigned distance); `None` if `point` is not finite
    /// or every object is filtered out.
    pub fn nearest_surface(
        &self,
        point: Vec3,
        filter: &dyn Fn(&ObjectGeometry) -> bool,
    ) -> Option<Hit> {
        if !point.is_finite() {
            return None;
        }
        let mut best: Option<Hit> = None;
        for object in self.objects.iter().filter(|o| filter(o)) {
            for part in &object.parts {
                let Some(shape) = &part.shape else { continue };
                // parry's distance is signed (negative inside closed meshes and behind open
                // ones); the documented contract is the unsigned distance.
                let d = shape.distance_to_point(&Pose::IDENTITY, point, false).abs();
                if best.as_ref().is_none_or(|b| d < b.distance_m) {
                    best = Some(Hit {
                        object_id: object.id.clone(),
                        part: part.name.clone(),
                        distance_m: d,
                    });
                }
            }
        }
        best
    }
}
