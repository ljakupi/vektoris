//! Building a [`Scene`] from a validated shot: every set and cast entry is resolved
//! (catalog ID, `file:` glTF, primitive or generator) and placed by its ground point.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use vektoris_assets::catalog::{Catalog, CatalogError};
use vektoris_assets::gltf_import::{ImportError, import_gltf};
use vektoris_assets::search::{SearchHit, SearchQuery};
use vektoris_camera::{Camera, CameraError, Lens};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::glam::{Quat, Vec3};
use vektoris_core::mesh::Mesh;
use vektoris_core::rotation;
use vektoris_core::transform::Transform;
use vektoris_schema::{
    self as schema, AssetRef, GeneratorKind, PrimitiveKind, SetEntry, Shot, ValidShot,
};

use crate::build_camera::camera_from_spec;
use crate::build_lights::lights_from_spec;
use crate::generators::{
    GeneratorError, OpeningKind, RoomOptions, Wall, ground, room, room_part_role,
};
use crate::primitives::{Primitive, PrimitiveError, primitive_mesh};
use crate::scene::{NodeId, Scene, SceneError};

/// A scene built from a shot, with the group node of every shot object.
#[derive(Debug, Clone)]
pub struct BuiltScene {
    /// The scene with the shot's camera, lights and background.
    pub scene: Scene,
    /// Shot object ID (set and cast) to the object's group node.
    pub objects: BTreeMap<String, NodeId>,
}

/// Builds the scene of `shot`: resolves every set and cast entry and places it with the
/// root transform T(position_m) · R · S(scale) at its ground point.
///
/// Catalog assets come from `catalog`; `file:` paths are resolved relative to `shot_dir`.
///
/// # Errors
/// [`BuildError::AssetsMissing`] listing every unknown catalog ID with search
/// candidates; [`BuildError::Camera`] if the shot camera has an invalid lens or is
/// positioned at its look-at target; the other variants for unreadable files, catalog,
/// primitive, generator and scene errors.
pub fn build_scene(
    shot: &ValidShot,
    catalog: &Catalog,
    shot_dir: &Path,
) -> Result<BuiltScene, BuildError> {
    let shot_data = shot.shot();
    let entries = placements(shot_data);

    // Collect every unknown catalog ID before building anything.
    let mut missing = Vec::new();
    for entry in &entries {
        if let Some(AssetRef::Catalog { category, name }) = entry.asset
            && catalog.get(&format!("{category}/{name}")).is_none()
        {
            let hits = catalog.search(&SearchQuery {
                text: name.replace('_', " "),
                category: Some(category.clone()),
                limit: Some(MAX_CANDIDATES),
                ..SearchQuery::default()
            });
            missing.push(MissingAsset {
                object_id: entry.id.to_owned(),
                reference: format!("catalog:{category}/{name}"),
                candidates: hits,
            });
        }
    }
    if !missing.is_empty() {
        return Err(BuildError::AssetsMissing(missing));
    }

    let mut scene = Scene::new(placeholder_camera());
    let mut objects = BTreeMap::new();
    for entry in &entries {
        let root = entry.root();
        let group = match entry.source() {
            Source::Asset(AssetRef::Catalog { category, name }) => {
                let model = catalog.load_model(&format!("{category}/{name}"))?;
                scene.add_model(&model, entry.id, None, root)?
            }
            Source::Asset(AssetRef::File(relative)) => {
                let path = shot_dir.join(relative);
                let model = import_gltf(&path).map_err(|source| BuildError::FileAsset {
                    object_id: entry.id.to_owned(),
                    path,
                    source,
                })?;
                let ground = model
                    .bounds()
                    .map_or(Vec3::ZERO, |bounds| bounds.ground_point());
                scene.add_model(
                    &model,
                    entry.id,
                    None,
                    entry.root_with_ground_offset(ground),
                )?
            }
            Source::Primitive(kind, size_m, color) => {
                let mesh = primitive_mesh(primitive_kind(kind), Vec3::from_array(size_m), color)
                    .map_err(|source| BuildError::Primitive {
                        object_id: entry.id.to_owned(),
                        source,
                    })?;
                add_parts(
                    &mut scene,
                    entry.id,
                    root,
                    vec![("mesh".to_owned(), mesh)],
                    false,
                )?
            }
            Source::Room(size_m, openings, color) => {
                let mut options = RoomOptions::default();
                if let Some(color) = color {
                    options.floor_color = color;
                    options.wall_color = color;
                }
                let parts =
                    room(Vec3::from_array(size_m), &openings, &options).map_err(|source| {
                        BuildError::Generator {
                            object_id: entry.id.to_owned(),
                            source,
                        }
                    })?;
                add_parts(&mut scene, entry.id, root, parts, true)?
            }
            Source::Ground(size_m, color) => {
                let mesh = ground([size_m[0], size_m[2]], color).map_err(|source| {
                    BuildError::Generator {
                        object_id: entry.id.to_owned(),
                        source,
                    }
                })?;
                add_parts(
                    &mut scene,
                    entry.id,
                    root,
                    vec![("mesh".to_owned(), mesh)],
                    false,
                )?
            }
        };
        objects.insert(entry.id.to_owned(), group);
    }

    scene.camera = camera_from_spec(&shot_data.camera, &objects, &scene)?;
    scene.lights = lights_from_spec(shot_data.lighting.as_ref());
    if let Some(background) = &shot_data.background
        && let Ok(color) = background.parse::<Srgb8>()
    {
        scene.background = color;
    }
    Ok(BuiltScene { scene, objects })
}

/// Maximum number of search candidates per missing asset.
const MAX_CANDIDATES: usize = 5;
/// Default primitive colour `#b9b2a6`, the same as the renderer's clay colour.
const DEFAULT_PRIMITIVE_COLOR: Srgb8 = Srgb8 {
    r: 0xb9,
    g: 0xb2,
    b: 0xa6,
};
/// Default ground colour `#7d8a6a`.
const DEFAULT_GROUND_COLOR: Srgb8 = Srgb8 {
    r: 0x7d,
    g: 0x8a,
    b: 0x6a,
};

fn placeholder_camera() -> Camera {
    Camera::look_at(
        Vec3::new(0.0, 1.6, 5.0),
        Vec3::new(0.0, 1.0, 0.0),
        Lens::default(),
    )
    .expect("the placeholder camera looks at a different point with the default lens")
}

/// What an entry is made of.
enum Source<'a> {
    Asset(&'a AssetRef),
    Primitive(PrimitiveKind, [f32; 3], LinearRgb),
    Room([f32; 3], Vec<crate::generators::Opening>, Option<LinearRgb>),
    Ground([f32; 3], LinearRgb),
}

/// The placement and source fields shared by set and cast entries.
struct Entry<'a> {
    id: &'a str,
    asset: Option<&'a AssetRef>,
    set: Option<&'a SetEntry>,
    position_m: [f32; 3],
    yaw_deg: Option<f32>,
    rotation_deg: Option<[f32; 3]>,
    scale: f32,
}

fn placements(shot: &Shot) -> Vec<Entry<'_>> {
    let set = shot.set.iter().map(|e| Entry {
        id: &e.id,
        asset: e.asset.as_ref(),
        set: Some(e),
        position_m: e.position_m,
        yaw_deg: e.yaw_deg,
        rotation_deg: e.rotation_deg,
        scale: e.scale,
    });
    let cast = shot.cast.iter().map(|e| Entry {
        id: &e.id,
        asset: Some(&e.asset),
        set: None,
        position_m: e.position_m,
        yaw_deg: e.yaw_deg,
        rotation_deg: e.rotation_deg,
        scale: e.scale,
    });
    set.chain(cast).collect()
}

fn color_of(text: Option<&str>) -> Option<LinearRgb> {
    // The shot is validated, so a present colour parses.
    text.and_then(|t| t.parse::<Srgb8>().ok())
        .map(LinearRgb::from)
}

impl<'a> Entry<'a> {
    fn rotation(&self) -> Quat {
        match (self.yaw_deg, self.rotation_deg) {
            (Some(yaw), _) => rotation::yaw_deg(yaw),
            (None, Some(euler)) => rotation::euler_xyz_deg(euler),
            (None, None) => Quat::IDENTITY,
        }
    }

    /// T(position_m) · R · S(scale).
    fn root(&self) -> Transform {
        Transform::new(
            Vec3::from_array(self.position_m),
            self.rotation(),
            Vec3::splat(self.scale),
        )
    }

    /// T(position_m) · R · S(scale) · T(−ground).
    fn root_with_ground_offset(&self, ground: Vec3) -> Transform {
        let root = self.root();
        Transform::new(
            root.translation - root.rotation * (ground * self.scale),
            root.rotation,
            root.scale,
        )
    }

    fn source(&self) -> Source<'a> {
        let Some(set) = self.set else {
            // A cast entry always has a required asset.
            return Source::Asset(self.asset.expect("a cast entry always has an asset"));
        };
        let size = set.size_m.unwrap_or([0.0; 3]);
        let color = color_of(set.color.as_deref());
        match (self.asset, set.primitive, set.generator) {
            (Some(asset), _, _) => Source::Asset(asset),
            (None, Some(kind), _) => Source::Primitive(
                kind,
                size,
                color.unwrap_or_else(|| LinearRgb::from(DEFAULT_PRIMITIVE_COLOR)),
            ),
            (None, None, Some(GeneratorKind::Ground)) => Source::Ground(
                size,
                color.unwrap_or_else(|| LinearRgb::from(DEFAULT_GROUND_COLOR)),
            ),
            (None, None, Some(GeneratorKind::Room)) => {
                Source::Room(size, set.openings.iter().map(map_opening).collect(), color)
            }
            (None, None, None) => {
                unreachable!("a ValidShot set entry has exactly one source")
            }
        }
    }
}

fn primitive_kind(kind: PrimitiveKind) -> Primitive {
    match kind {
        PrimitiveKind::Box => Primitive::Box,
        PrimitiveKind::Plane => Primitive::Plane,
        PrimitiveKind::Cylinder => Primitive::Cylinder,
        PrimitiveKind::Sphere => Primitive::Sphere,
        PrimitiveKind::Capsule => Primitive::Capsule,
        PrimitiveKind::Wedge => Primitive::Wedge,
        PrimitiveKind::Stairs => Primitive::Stairs,
    }
}

fn map_opening(o: &schema::Opening) -> crate::generators::Opening {
    crate::generators::Opening {
        wall: match o.wall {
            schema::Wall::North => Wall::North,
            schema::Wall::South => Wall::South,
            schema::Wall::East => Wall::East,
            schema::Wall::West => Wall::West,
        },
        kind: match o.kind {
            schema::OpeningKind::Door => OpeningKind::Door,
            schema::OpeningKind::Window => OpeningKind::Window,
        },
        offset_m: o.offset_m,
        width_m: o.width_m,
        height_m: o.height_m,
        sill_m: o.sill_m,
    }
}

/// Adds a group node named `id` and one child per `(part name, mesh)`, named `"{id}/{part}"`.
fn add_parts(
    scene: &mut Scene,
    id: &str,
    root: Transform,
    parts: Vec<(String, Mesh)>,
    tag_room_parts: bool,
) -> Result<NodeId, SceneError> {
    let group = scene.add_node(id, None, root, None)?;
    for (part, mesh) in parts {
        let mesh = scene.add_mesh(mesh);
        let node = scene.add_node(
            format!("{id}/{part}"),
            Some(group),
            Transform::IDENTITY,
            Some(mesh),
        )?;
        if tag_room_parts {
            scene.node_mut(node).role = room_part_role(&part);
        }
    }
    Ok(group)
}

/// `"2 catalog assets missing: shelf (catalog:a/b), lamp (catalog:c/d)"`.
fn missing_message(missing: &[MissingAsset]) -> String {
    let list: Vec<String> = missing
        .iter()
        .map(|m| format!("{} ({})", m.object_id, m.reference))
        .collect();
    let noun = if missing.len() == 1 {
        "asset"
    } else {
        "assets"
    };
    format!(
        "{} catalog {noun} missing: {}",
        missing.len(),
        list.join(", ")
    )
}

/// Why a scene could not be built from a shot.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// One or more catalog IDs do not exist; every missing ID is listed.
    #[error("{}", missing_message(.0))]
    AssetsMissing(Vec<MissingAsset>),
    /// A `file:` asset could not be imported.
    #[error("object `{object_id}`: cannot import file asset {}: {source}", path.display())]
    FileAsset {
        /// The shot object ID.
        object_id: String,
        /// The resolved path (`shot_dir` joined with the shot's relative path).
        path: PathBuf,
        /// The import error.
        source: ImportError,
    },
    /// A catalog asset could not be loaded.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// A primitive entry has a size its primitive cannot be built with.
    #[error("object `{object_id}`: {source}")]
    Primitive {
        /// The shot object ID.
        object_id: String,
        /// The primitive error.
        source: PrimitiveError,
    },
    /// A generator entry (room, ground) could not be generated.
    #[error("object `{object_id}`: {source}")]
    Generator {
        /// The shot object ID.
        object_id: String,
        /// The generator error.
        source: GeneratorError,
    },
    /// The scene graph rejected a node.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// The shot's camera cannot be built: an invalid lens, or the camera is positioned at
    /// its look-at target.
    #[error("camera: {0}")]
    Camera(#[from] CameraError),
}

/// A catalog ID that does not exist, with search candidates.
#[derive(Debug, Clone, Serialize)]
pub struct MissingAsset {
    /// The shot object ID that references the asset.
    pub object_id: String,
    /// The asset reference as written in the shot, e.g. `"catalog:furniture/chair_wood_01"`.
    pub reference: String,
    /// Up to 5 catalog search hits for the reference's name in its category.
    pub candidates: Vec<SearchHit>,
}
