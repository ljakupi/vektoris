//! Ground contact: objects stand on the ground or on the surface below them.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// Allowed gap or overlap between an object's bottom and its support, metres.
pub const TOLERANCE_M: f32 = 0.02;

/// Height above the object's bottom where support rays start (at most half its height), metres.
pub const PROBE_HEIGHT_M: f32 = 0.25;

/// Depth below y = 0 down to which supports are found, metres.
pub const MAX_DROP_M: f32 = 1000.0;

/// Props, characters and primitives stand on the ground or on the surface below them.
#[derive(Debug, Clone, Copy, Default)]
pub struct GroundContact;

impl Validator for GroundContact {
    fn name(&self) -> &'static str {
        todo!("#29")
    }

    fn codes(&self) -> &'static [&'static str] {
        todo!("#29")
    }

    fn check(&self, _ctx: &ValidationContext<'_>, _out: &mut Vec<Diagnostic>) {
        todo!("#29")
    }
}
