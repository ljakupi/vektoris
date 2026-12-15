//! Line of sight: required subjects are not hidden behind other objects.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// Maximum number of sample points per subject.
pub const MAX_SAMPLES: usize = 64;

/// Hits closer than this to the sample point are ignored, metres.
pub const SURFACE_EPSILON_M: f32 = 0.01;

/// Visible fraction below which a subject counts as blocked.
pub const BLOCKED_BELOW: f32 = 0.2;

/// Visible fraction below which a subject counts as partly blocked.
pub const PARTLY_BLOCKED_BELOW: f32 = 0.6;

/// Required subjects are not hidden behind other objects.
#[derive(Debug, Clone, Copy, Default)]
pub struct LineOfSight;

impl Validator for LineOfSight {
    fn name(&self) -> &'static str {
        todo!()
    }

    fn codes(&self) -> &'static [&'static str] {
        todo!()
    }

    fn check(&self, _ctx: &ValidationContext<'_>, _out: &mut Vec<Diagnostic>) {
        todo!()
    }
}
