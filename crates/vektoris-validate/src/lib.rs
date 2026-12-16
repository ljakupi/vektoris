//! Spatial validators (framing, clearance, line of sight, ground contact, interpenetration, scale, motion) built on parry3d, with structured diagnostics.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod clearance;
pub mod context;
pub mod diagnostic;
pub mod framing;
pub mod ground_contact;
pub mod interpenetration;
pub mod line_of_sight;
pub mod registry;
pub mod report;
pub mod scale;
pub mod validator;
pub mod world;

pub use clearance::CameraClearance;
pub use context::{
    CatalogInfo, ObjectKind, SceneObject, ValidateError, ValidationContext, ValidationInput,
};
pub use diagnostic::{Diagnostic, Severity, TimeRange};
pub use framing::Framing;
pub use ground_contact::GroundContact;
pub use interpenetration::Interpenetration;
pub use line_of_sight::LineOfSight;
pub use registry::default_validators;
pub use report::{Counts, Report};
pub use scale::ScaleSanity;
pub use validator::{Validator, run_validators};
pub use world::{CollisionWorld, Hit, ObjectGeometry, Part};
