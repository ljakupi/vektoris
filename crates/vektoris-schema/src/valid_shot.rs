//! A shot that passed semantic validation.

use vektoris_core::{id::ObjectId, time::FrameRate};

use crate::shot::Shot;

/// A shot guaranteed to be semantically valid; constructed only by
/// [`validate`](crate::validate::validate).
#[derive(Debug, Clone, PartialEq)]
pub struct ValidShot(pub(crate) Shot);

impl ValidShot {
    /// The validated shot data.
    pub fn shot(&self) -> &Shot {
        todo!("RED #13: ValidShot::shot")
    }

    /// The shot's frame rate.
    pub fn frame_rate(&self) -> FrameRate {
        todo!("RED #13: ValidShot::frame_rate")
    }

    /// Number of frames: `duration_s × fps`.
    pub fn frame_count(&self) -> u32 {
        todo!("RED #13: ValidShot::frame_count")
    }

    /// The shot ID.
    pub fn shot_id(&self) -> ObjectId {
        todo!("RED #13: ValidShot::shot_id")
    }
}
