//! The validator input: an evaluated scene, its shot objects and the checked time range.

use serde::Serialize;
use vektoris_scene::{NodeId, Scene};

use crate::diagnostic::TimeRange;
use crate::world::CollisionWorld;

/// What kind of shot entry an object comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    /// A catalog or file asset placed as a prop.
    Prop,
    /// A character.
    Character,
    /// A primitive set piece (box, cylinder, ...).
    Primitive,
    /// A generated room.
    Room,
    /// A generated ground plane.
    Ground,
}

/// Catalog facts about an object's asset.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogInfo {
    /// Catalog ID, e.g. `"furniture/table_round"`.
    pub id: String,
    /// Catalog tags.
    pub tags: Vec<String>,
    /// Catalog dimensions x × y × z in metres.
    pub dimensions_m: [f32; 3],
}

/// One shot object in the evaluated scene.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    /// Shot object ID.
    pub id: String,
    /// The object's group node (`BuiltScene::objects`).
    pub node: NodeId,
    /// Kind of shot entry.
    pub kind: ObjectKind,
    /// The shot entry's uniform scale.
    pub scale: f32,
    /// Catalog facts, for catalog assets.
    pub catalog: Option<CatalogInfo>,
}

/// Everything the validators look at.
#[derive(Debug, Clone)]
pub struct ValidationInput<'a> {
    /// The evaluated scene.
    pub scene: &'a Scene,
    /// The shot objects, in any order.
    pub objects: Vec<SceneObject>,
    /// Object IDs that must be in frame.
    pub required_in_frame: Vec<String>,
    /// Output size `[width, height]` in pixels.
    pub output_px: [u32; 2],
    /// Time range the evaluated scene stands for.
    pub time_range: TimeRange,
}

/// A checked [`ValidationInput`] with its collision world, built once.
#[derive(Debug)]
pub struct ValidationContext<'a> {
    input: ValidationInput<'a>,
    world: CollisionWorld,
}

impl<'a> ValidationContext<'a> {
    /// Checks `input`, sorts its objects by ID and builds the collision world.
    ///
    /// # Errors
    /// [`ValidateError::DuplicateObject`], [`ValidateError::UnknownSubject`],
    /// [`ValidateError::InvalidOutputSize`] or [`ValidateError::InvalidTimeRange`].
    pub fn new(input: ValidationInput<'a>) -> Result<Self, ValidateError> {
        let mut input = input;
        input.objects.sort_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = input.objects.windows(2).find(|w| w[0].id == w[1].id) {
            return Err(ValidateError::DuplicateObject {
                id: pair[0].id.clone(),
            });
        }
        let [width_px, height_px] = input.output_px;
        if width_px == 0 || height_px == 0 {
            return Err(ValidateError::InvalidOutputSize {
                width_px,
                height_px,
            });
        }
        let TimeRange { from_s, to_s } = input.time_range;
        if !from_s.is_finite() || !to_s.is_finite() || from_s >= to_s {
            return Err(ValidateError::InvalidTimeRange { from_s, to_s });
        }
        if let Some(id) = input
            .required_in_frame
            .iter()
            .find(|id| input.objects.binary_search_by(|o| o.id.cmp(id)).is_err())
        {
            return Err(ValidateError::UnknownSubject { id: id.clone() });
        }
        let world = CollisionWorld::new(input.scene, &input.objects);
        Ok(Self { input, world })
    }

    /// The evaluated scene.
    pub fn scene(&self) -> &Scene {
        self.input.scene
    }

    /// The objects, sorted by ID.
    pub fn objects(&self) -> &[SceneObject] {
        &self.input.objects
    }

    /// The object with ID `id`.
    pub fn object(&self, id: &str) -> Option<&SceneObject> {
        self.input
            .objects
            .binary_search_by(|o| o.id.as_str().cmp(id))
            .ok()
            .map(|i| &self.input.objects[i])
    }

    /// Object IDs that must be in frame.
    pub fn required_in_frame(&self) -> &[String] {
        &self.input.required_in_frame
    }

    /// Output size `[width, height]` in pixels.
    pub fn output_px(&self) -> [u32; 2] {
        self.input.output_px
    }

    /// Time range the evaluated scene stands for.
    pub fn time_range(&self) -> TimeRange {
        self.input.time_range
    }

    /// The collision world of the scene's objects.
    pub fn world(&self) -> &CollisionWorld {
        &self.world
    }
}

/// Why a [`ValidationInput`] was rejected.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ValidateError {
    /// Two objects share an ID.
    #[error("object id `{id}` appears twice")]
    DuplicateObject {
        /// The duplicated ID.
        id: String,
    },
    /// A required subject is not one of the objects.
    #[error("required subject `{id}` is not an object")]
    UnknownSubject {
        /// The unknown ID.
        id: String,
    },
    /// The output width or height is 0.
    #[error("invalid output size {width_px}x{height_px} px")]
    InvalidOutputSize {
        /// Output width in pixels.
        width_px: u32,
        /// Output height in pixels.
        height_px: u32,
    },
    /// The time range is empty, reversed or not finite.
    #[error("invalid time range [{from_s}, {to_s})")]
    InvalidTimeRange {
        /// Start in seconds.
        from_s: f64,
        /// End in seconds.
        to_s: f64,
    },
}
