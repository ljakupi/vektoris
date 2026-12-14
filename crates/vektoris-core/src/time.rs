//! Frame rates and frame/time conversion (see `docs/conventions.md`, "Time").
//!
//! Frame `n` is evaluated at `t = n / fps` seconds; a shot of `duration_s` seconds has
//! `duration_s × fps` frames, which must be a whole number.

/// Frame rates (frames per second) supported in shot files.
pub const SUPPORTED_FPS: [u32; 6] = [24, 25, 30, 48, 50, 60];

/// A validated frame rate, one of [`SUPPORTED_FPS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameRate(u32);

impl FrameRate {
    /// Creates a frame rate from frames per second.
    ///
    /// # Errors
    /// [`TimeError::UnsupportedFps`] if `fps` is not in [`SUPPORTED_FPS`].
    pub fn new(fps: u32) -> Result<Self, TimeError> {
        if SUPPORTED_FPS.contains(&fps) {
            Ok(Self(fps))
        } else {
            Err(TimeError::UnsupportedFps { fps })
        }
    }

    /// Frames per second.
    pub fn get(self) -> u32 {
        self.0
    }

    /// Time of frame `frame` in seconds: `t = frame / fps`.
    pub fn frame_time_s(self, frame: u32) -> f64 {
        f64::from(frame) / f64::from(self.0)
    }

    /// Number of frames in a shot of `duration_s` seconds: `duration_s × fps`.
    ///
    /// # Errors
    /// [`TimeError::NonPositiveDuration`] if `duration_s <= 0`;
    /// [`TimeError::FractionalFrameCount`] if `duration_s × fps` is not a whole number
    /// (within 1e-6).
    pub fn frame_count(self, duration_s: f64) -> Result<u32, TimeError> {
        if duration_s.is_nan() || duration_s <= 0.0 {
            return Err(TimeError::NonPositiveDuration { duration_s });
        }
        let frames = duration_s * f64::from(self.0);
        let rounded = frames.round();
        let fractional = TimeError::FractionalFrameCount {
            duration_s,
            fps: self.0,
        };
        if (frames - rounded).abs() > 1e-6 || rounded > f64::from(u32::MAX) {
            return Err(fractional);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded is a positive whole number checked to fit in u32"
        )]
        let count = rounded as u32;
        Ok(count)
    }

    /// Index of the frame shown at time `t_s`: `floor(t_s × fps + 1e-9)`.
    pub fn frame_at_s(self, t_s: f64) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "float-to-int casts saturate: negative and NaN times map to frame 0"
        )]
        let frame = (t_s * f64::from(self.0) + 1e-9).floor() as u32;
        frame
    }
}

/// Errors from frame-rate and duration validation.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TimeError {
    /// The frame rate is not one of [`SUPPORTED_FPS`].
    #[error("unsupported frame rate {fps} fps (supported: 24, 25, 30, 48, 50, 60)")]
    UnsupportedFps {
        /// The rejected frame rate.
        fps: u32,
    },
    /// The duration is zero or negative.
    #[error("duration must be positive, got {duration_s} s")]
    NonPositiveDuration {
        /// The rejected duration in seconds.
        duration_s: f64,
    },
    /// `duration_s × fps` is not a whole number of frames.
    #[error("duration {duration_s} s at {fps} fps is not a whole number of frames")]
    FractionalFrameCount {
        /// The rejected duration in seconds.
        duration_s: f64,
        /// The frame rate.
        fps: u32,
    },
}

#[cfg(test)]
mod tests;
