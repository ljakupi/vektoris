//! Framing: required subjects are inside the camera view, not cropped and not tiny.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// Pixels a subject may extend beyond the image edge before it counts as cropped.
pub const CROP_TOLERANCE_PX: f32 = 0.5;

/// Below this fraction of the image width or height a subject is reported as too small.
pub const MIN_SCREEN_FRACTION: f32 = 0.02;

/// Required subjects are inside the camera view, not cropped and not tiny.
#[derive(Debug, Clone, Copy, Default)]
pub struct Framing;

impl Validator for Framing {
    fn name(&self) -> &'static str {
        todo!("#26")
    }

    fn codes(&self) -> &'static [&'static str] {
        todo!("#26")
    }

    fn check(&self, _ctx: &ValidationContext<'_>, _out: &mut Vec<Diagnostic>) {
        todo!("#26")
    }
}
