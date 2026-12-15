//! The registered validators.

use crate::framing::Framing;
use crate::validator::Validator;

/// The registered validators, in a fixed order.
pub fn default_validators() -> Vec<Box<dyn Validator>> {
    vec![Box::new(Framing)]
}
