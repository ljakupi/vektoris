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

    /// Distance along the vertical ray from `origin` (up or down) to the nearest triangle
    /// within `max_m`, edges and corners included; `None` if the line misses the part. The
    /// part's bounds in x and z are tested first.
    fn vertical_hit(&self, origin: Vec3, up: bool, max_m: f32) -> Option<f32> {
        let b = self.bounds;
        if origin.x < b.min.x || origin.x > b.max.x || origin.z < b.min.z || origin.z > b.max.z {
            return None;
        }
        let (x, z) = (f64::from(origin.x), f64::from(origin.z));
        let mut best: Option<f32> = None;
        for t in self.triangles() {
            let Some(c) = triangle_crossing(&t, x, z) else {
                continue;
            };
            // A start on the surface hits at 0; so does one at most 1e-6 m beyond it, which
            // covers f64 rounding of the height (not f32 steps: above about 16 m they are larger).
            let d = if up { c.y - origin.y } else { origin.y - c.y };
            let d = if d > -1e-6 { d.max(0.0) } else { continue };
            if d <= max_m && best.is_none_or(|n| d < n) {
                best = Some(d);
            }
        }
        best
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

/// Which side of a surface a vertical line crosses it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Facing {
    /// The surface normal points up (a top face).
    Up,
    /// The surface normal points down (an underside).
    Down,
}

/// One crossing of a vertical line with a triangle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Crossing {
    /// Height of the crossing, metres.
    pub y: f32,
    /// Whether the surface there faces up or down.
    pub facing: Facing,
}

/// The crossing of the vertical line at `(x, z)` with triangle `t`, if the line hits it. The
/// edges and corners of the triangle count (barycentric weights down to `-1e-9`), so a line
/// on an edge shared by two triangles crosses both. Edge-on (vertical) triangles are ignored.
/// Computed in `f64`.
pub(crate) fn triangle_crossing(t: &[Vec3; 3], x: f64, z: f64) -> Option<Crossing> {
    let p = t.map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)]);
    let edge = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
    let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
    let sum = w[0] + w[1] + w[2];
    if sum.abs() < 1e-14 {
        return None;
    }
    let l = w.map(|v| v / sum);
    if l.iter().any(|v| *v < -1e-9) {
        return None;
    }
    let y = l[0] * p[0][1] + l[1] * p[1][1] + l[2] * p[2][1];
    // The x-z orientation of a triangle is opposite to the sign of its +Y normal.
    let facing = if sum < 0.0 { Facing::Up } else { Facing::Down };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "heights are f32 in the world"
    )]
    Some(Crossing {
        y: y as f32,
        facing,
    })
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
    ///
    /// Exactly vertical rays (`direction` along ±Y, with x and z exactly 0) are answered by a
    /// separate f64 triangle test alone, not by parry3d: hits on the edges and corners of
    /// triangles count, and edge-on (vertical) triangles are ignored. parry3d's ray cast can
    /// miss a triangle when the ray lies on the edge of its bounding box, and can report a hit
    /// on an edge-on triangle, both depending on the ray's start and length. A ray that is
    /// almost but not exactly vertical goes through parry3d.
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
        let vertical = dir.x == 0.0 && dir.z == 0.0;
        let mut best: Option<Hit> = None;
        for object in self.objects.iter().filter(|o| filter(o)) {
            for part in &object.parts {
                let Some(shape) = &part.shape else { continue };
                let hit = if vertical {
                    part.vertical_hit(origin, dir.y > 0.0, max_m)
                } else {
                    shape.cast_ray(&Pose::IDENTITY, &ray, max_m, false)
                };
                let Some(t) = hit else { continue };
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
