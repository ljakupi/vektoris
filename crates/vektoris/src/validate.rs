//! Validating a shot: load, build, map to validator input and run the registered
//! validators.

use std::path::{Path, PathBuf};

use vektoris_assets::catalog::Catalog;
use vektoris_scene::{BuiltScene, NodeId};
use vektoris_schema::{AssetRef, GeneratorKind, ValidShot};
use vektoris_validate::{
    CatalogInfo, ObjectKind, Report, SceneObject, TimeRange, ValidationContext, ValidationInput,
    default_validators, run_validators,
};

use crate::error::Error;
use crate::shot::build_shot;

/// Options for [`validate_shot`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidateOptions {
    /// Catalog directory; `None` uses the bundled catalog.
    pub catalog: Option<PathBuf>,
}

/// Loads, builds and validates the shot at `path`.
///
/// # Errors
/// [`Error::Schema`] or [`Error::Invalid`] if the shot cannot be loaded (validators do
/// not run); [`Error::Catalog`] if the catalog cannot be loaded; [`Error::AssetsMissing`]
/// or [`Error::Build`] if the scene cannot be built; [`Error::Validate`] if the validator
/// input is rejected (unreachable for schema-valid shots). Spatial problems are never
/// errors: they are diagnostics in the returned [`Report`]. See [`Error::report`] for the
/// stable codes.
pub fn validate_shot(path: &Path, options: &ValidateOptions) -> Result<Report, Error> {
    let (shot, built, catalog) = build_shot(path, options.catalog.as_deref())?;
    let input = validation_input(&shot, &built, &catalog);
    let ctx = ValidationContext::new(input)?;
    Ok(run_validators(&ctx, &default_validators()))
}

/// Maps a validated shot and its built scene to validator input: one object per set and
/// cast entry (kind from the entry, scale from the shot, catalog facts for `catalog:`
/// assets), `require_in_frame` in shot order, the output size and the whole shot as the
/// time range `[0, duration_s)`.
///
/// # Panics
/// If `built` was not built from `shot` (an object of the shot has no node).
pub fn validation_input<'a>(
    shot: &ValidShot,
    built: &'a BuiltScene,
    catalog: &Catalog,
) -> ValidationInput<'a> {
    let data = shot.shot();
    let catalog_info = |asset: &AssetRef| match asset {
        AssetRef::Catalog { category, name } => {
            let id = format!("{category}/{name}");
            catalog.get(&id).map(|entry| CatalogInfo {
                id,
                tags: entry.tags.clone(),
                dimensions_m: entry.dimensions_m,
            })
        }
        AssetRef::File(_) => None,
    };
    let mut objects = Vec::with_capacity(data.set.len() + data.cast.len());
    for entry in &data.set {
        let node = built_node(built, &entry.id);
        let (kind, catalog) = match (&entry.asset, entry.primitive, entry.generator) {
            (Some(asset), _, _) => (ObjectKind::Prop, catalog_info(asset)),
            (None, Some(_), _) => (ObjectKind::Primitive, None),
            (None, None, Some(GeneratorKind::Room)) => (ObjectKind::Room, None),
            (None, None, Some(GeneratorKind::Ground)) => (ObjectKind::Ground, None),
            (None, None, None) => {
                unreachable!("a validated set entry has an asset, primitive or generator")
            }
        };
        objects.push(SceneObject {
            id: entry.id.clone(),
            node,
            kind,
            scale: entry.scale,
            catalog,
        });
    }
    for entry in &data.cast {
        let node = built_node(built, &entry.id);
        objects.push(SceneObject {
            id: entry.id.clone(),
            node,
            kind: ObjectKind::Character,
            scale: entry.scale,
            catalog: catalog_info(&entry.asset),
        });
    }
    objects.sort_by(|a, b| a.id.cmp(&b.id));
    ValidationInput {
        scene: &built.scene,
        objects,
        required_in_frame: data.require_in_frame.clone(),
        output_px: [data.output.width_px, data.output.height_px],
        time_range: TimeRange {
            from_s: 0.0,
            to_s: data.duration_s,
        },
    }
}

/// The node of shot object `id`; present for every entry of the shot `built` came from.
fn built_node(built: &BuiltScene, id: &str) -> NodeId {
    *built
        .objects
        .get(id)
        .expect("the scene was built from this shot, so every object has a node")
}
