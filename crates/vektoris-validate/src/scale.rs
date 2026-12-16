//! Scale sanity: catalog objects have plausible real-world sizes and scale factors.

use crate::context::{SceneObject, ValidationContext};
use crate::diagnostic::Diagnostic;
use crate::validator::Validator;

/// A class of real-world objects and its plausible height range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceSize {
    /// Class name, e.g. `"chair"`.
    pub class: &'static str,
    /// Lowercase words that put an object into the class.
    pub keywords: &'static [&'static str],
    /// Smallest plausible height in metres (inclusive).
    pub min_height_m: f32,
    /// Largest plausible height in metres (inclusive).
    pub max_height_m: f32,
}

/// The reference table, most specific classes first.
pub const REFERENCE_SIZES: &[ReferenceSize] = &[];

/// Smallest scale factor without an info hint (inclusive; characters are exempt).
pub const MIN_FACTOR: f32 = 0.8;

/// Largest scale factor without an info hint (inclusive; characters are exempt).
pub const MAX_FACTOR: f32 = 1.25;

/// The class of a catalog object: the first class in table order with a keyword among the
/// words of the name part of the catalog ID, else among the words of the tags, else
/// `person` for a character. `None` if unclassified or without catalog facts.
pub fn classify(object: &SceneObject) -> Option<&'static ReferenceSize> {
    todo!("issue #31: classify {}", object.id)
}

/// Catalog objects have plausible real-world sizes and scale factors.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScaleSanity;

impl Validator for ScaleSanity {
    fn name(&self) -> &'static str {
        todo!("issue #31")
    }

    fn codes(&self) -> &'static [&'static str] {
        todo!("issue #31")
    }

    fn check(&self, _ctx: &ValidationContext<'_>, _out: &mut Vec<Diagnostic>) {
        todo!("issue #31")
    }
}
