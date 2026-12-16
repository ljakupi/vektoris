//! The registered validators.

use crate::clearance::CameraClearance;
use crate::framing::Framing;
use crate::ground_contact::GroundContact;
use crate::interpenetration::Interpenetration;
use crate::line_of_sight::LineOfSight;
use crate::scale::ScaleSanity;
use crate::validator::Validator;

/// The registered validators, in a fixed order.
pub fn default_validators() -> Vec<Box<dyn Validator>> {
    vec![
        Box::new(Framing),
        Box::new(CameraClearance),
        Box::new(LineOfSight),
        Box::new(GroundContact),
        Box::new(Interpenetration),
        Box::new(ScaleSanity),
    ]
}
