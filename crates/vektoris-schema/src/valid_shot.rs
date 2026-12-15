//! A shot that passed semantic validation.

use vektoris_core::{id::ObjectId, time::FrameRate};

use crate::shot::Shot;

/// A shot guaranteed to be semantically valid; constructed only by
/// [`validate`](crate::validate::validate).
#[derive(Debug, Clone, PartialEq)]
pub struct ValidShot {
    pub(crate) shot: Shot,
    pub(crate) frame_rate: FrameRate,
    pub(crate) frame_count: u32,
    pub(crate) shot_id: ObjectId,
}

impl ValidShot {
    /// The validated shot data.
    pub fn shot(&self) -> &Shot {
        &self.shot
    }

    /// The shot's frame rate.
    pub fn frame_rate(&self) -> FrameRate {
        self.frame_rate
    }

    /// Number of frames: `duration_s × fps`.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// The shot ID.
    pub fn shot_id(&self) -> ObjectId {
        self.shot_id.clone()
    }
}
