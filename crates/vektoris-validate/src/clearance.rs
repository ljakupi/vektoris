//! Camera clearance: the camera is not inside geometry, below the ground or too close to a
//! surface.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// Minimum distance between the camera and any surface (ground objects excluded), metres.
pub const MIN_CLEARANCE_M: f32 = 0.25;

/// How far below y = 0 the camera may be before it counts as below ground, metres.
pub const GROUND_TOLERANCE_M: f32 = 0.001;

/// The camera is not inside geometry, not below the ground and not too close to a surface.
#[derive(Debug, Clone, Copy, Default)]
pub struct CameraClearance;

impl Validator for CameraClearance {
    fn name(&self) -> &'static str {
        todo!("#27")
    }

    fn codes(&self) -> &'static [&'static str] {
        todo!("#27")
    }

    fn check(&self, _ctx: &ValidationContext<'_>, _out: &mut Vec<Diagnostic>) {
        todo!("#27")
    }
}
