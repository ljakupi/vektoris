//! Interpenetration: objects do not overlap each other.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// Overlap depth up to which touching objects are accepted, metres.
pub const TOLERANCE_M: f32 = 0.02;

/// Depth from which an overlap is an error instead of a warning, metres.
pub const ERROR_DEPTH_M: f32 = 0.10;

/// Objects (including room walls) do not overlap each other.
#[derive(Debug, Clone, Copy, Default)]
pub struct Interpenetration;

impl Validator for Interpenetration {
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
